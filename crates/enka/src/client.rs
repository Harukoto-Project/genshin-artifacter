use crate::{Catalog, Profile};
use anyhow::{Context, Result, ensure};
use reqwest::StatusCode;
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    io::{self, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use thiserror::Error;
use tokio::{
    fs,
    sync::{Mutex, OnceCell, Semaphore},
};

const DEFAULT_AGENT: &str = concat!(
    "genshin-artifacter/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Harukoto-Project/genshin-artifacter)"
);
const STORE: &str = "https://raw.githubusercontent.com/EnkaNetwork/API-docs/master/store/";
const JABREK: &str = "https://v2.jabrek.net/genshin/";
const ENKA: &str = "https://enka.network";

#[derive(Debug, Error)]
pub enum ProfileError {
    #[error("invalid UID")]
    InvalidUid,
    #[error("UID {0} is absent from the offline cache")]
    OfflineMiss(String),
    #[error("Enka returned HTTP {0}")]
    Upstream(StatusCode),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

#[derive(Clone)]
pub struct Client {
    shared: Arc<Shared>,
    offline: bool,
}

struct Shared {
    http: reqwest::Client,
    root: PathBuf,
    locks: [Mutex<()>; 64],
    downloads: Semaphore,
    catalog: OnceCell<Arc<Catalog>>,
}

impl Client {
    pub fn new(root: PathBuf, user_agent: Option<String>, offline: bool) -> Result<Self> {
        let user_agent = user_agent
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_AGENT.to_owned());
        let http = reqwest::Client::builder()
            .user_agent(&user_agent)
            .timeout(Duration::from_secs(25))
            .build()?;
        Ok(Self {
            shared: Arc::new(Shared {
                http,
                root,
                locks: std::array::from_fn(|_| Mutex::new(())),
                downloads: Semaphore::new(12),
                catalog: OnceCell::new(),
            }),
            offline,
        })
    }

    pub async fn profile(&self, uid: &str) -> Result<Profile, ProfileError> {
        if !matches!(uid.len(), 9 | 10) || !uid.bytes().all(|digit| digit.is_ascii_digit()) {
            return Err(ProfileError::InvalidUid);
        }
        let path = self.shared.root.join(format!("enka_{uid}.json"));
        let _guard = self.lock(&path).lock().await;
        if let Some(bytes) = read_cached(&path).await? {
            let profile = serde_json::from_slice::<Profile>(&bytes);
            if self.offline {
                return profile
                    .context("invalid cached Enka profile")
                    .map_err(Into::into);
            }
            if let Ok(profile) = profile {
                let age = fs::metadata(&path)
                    .await
                    .and_then(|meta| meta.modified())
                    .map(|modified| modified.elapsed().unwrap_or_default())
                    .context("reading Enka cache timestamp")?;
                if age < Duration::from_secs(profile.ttl) {
                    return Ok(profile);
                }
            }
        }
        if self.offline {
            return Err(ProfileError::OfflineMiss(uid.to_owned()));
        }

        let response = self
            .shared
            .http
            .get(format!("{ENKA}/api/uid/{uid}"))
            .send()
            .await
            .context("requesting Enka profile")?;
        if !response.status().is_success() {
            return Err(ProfileError::Upstream(response.status()));
        }
        let bytes = response.bytes().await.context("reading Enka profile")?;
        let profile = serde_json::from_slice(&bytes).context("decoding Enka profile")?;
        write_cache(path, bytes.to_vec()).await?;
        Ok(profile)
    }

    pub async fn catalog(&self) -> Result<Arc<Catalog>> {
        self.shared
            .catalog
            .get_or_try_init(|| async { Ok(Arc::new(Catalog::load(self).await?)) })
            .await
            .cloned()
    }

    pub async fn jabrek(&self, path: &str) -> Result<Vec<u8>> {
        self.asset("jabrek", JABREK, path).await
    }

    pub async fn icon(&self, path: &str) -> Result<Vec<u8>> {
        let path = path.strip_prefix("/ui/").unwrap_or(path);
        let path = if path.ends_with(".png") {
            path.to_owned()
        } else {
            format!("{path}.png")
        };
        self.asset("enka-ui", &format!("{ENKA}/ui/"), &path).await
    }

    pub(crate) async fn store(&self, path: &str) -> Result<Vec<u8>> {
        self.asset("store", STORE, path).await
    }

    async fn asset(&self, namespace: &str, base: &str, path: &str) -> Result<Vec<u8>> {
        ensure!(
            !path.is_empty()
                && path.bytes().all(|byte| byte.is_ascii_alphanumeric()
                    || matches!(byte, b'_' | b'-' | b'.' | b'/'))
                && Path::new(path)
                    .components()
                    .all(|component| matches!(component, Component::Normal(_))),
            "invalid asset path {path}"
        );
        let file = self.shared.root.join(namespace).join(path);
        let _guard = self.lock(&file).lock().await;
        if let Some(bytes) = read_cached(&file).await? {
            return Ok(bytes);
        }
        ensure!(
            !self.offline,
            "asset missing from offline cache: {namespace}/{path}"
        );
        let _permit = self.shared.downloads.acquire().await?;
        let url = format!("{base}{path}");
        let bytes = async {
            self.shared
                .http
                .get(&url)
                .send()
                .await?
                .error_for_status()?
                .bytes()
                .await
        }
        .await
        .with_context(|| format!("downloading {url}"))?
        .to_vec();
        write_cache(file, bytes.clone()).await?;
        Ok(bytes)
    }

    fn lock(&self, path: &Path) -> &Mutex<()> {
        let mut hash = DefaultHasher::new();
        path.hash(&mut hash);
        &self.shared.locks[hash.finish() as usize % self.shared.locks.len()]
    }
}

async fn read_cached(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path).await {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
    }
}

async fn write_cache(path: PathBuf, bytes: Vec<u8>) -> Result<()> {
    tokio::task::spawn_blocking(move || {
        let dir = path.parent().context("cache path has no parent")?;
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(&bytes)?;
        file.persist(&path)?;
        Ok(())
    })
    .await?
}
