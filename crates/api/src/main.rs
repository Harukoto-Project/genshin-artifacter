use anyhow::{Context, Result, bail};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use card::Format;
use clap::{Parser, Subcommand};
use enka::{Avatar, Catalog, Client, Profile, ProfileError};
use score::{Basis, BuildScore};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{env, path::PathBuf, sync::Arc};
use tokio::net::TcpListener;

const DEFAULT_QUALITY: u8 = 85;

#[derive(Parser)]
#[command(version, about = "Genshin Impact build card generator")]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    Render {
        #[arg(long)]
        uid: String,
        #[arg(long)]
        character: String,
        #[arg(long, default_value = "auto")]
        score_type: Basis,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        offline: bool,
    },
}

#[derive(Deserialize)]
struct ScoreQuery {
    #[serde(default)]
    score_type: Basis,
}

#[derive(Deserialize)]
struct ImageQuery {
    #[serde(default)]
    score_type: Basis,
    #[serde(default)]
    format: Format,
    quality: Option<u8>,
}

#[derive(Serialize)]
struct CharacterView<'a> {
    id: u32,
    name: String,
    name_ja: Option<&'a str>,
}

#[derive(Serialize)]
struct ProfileView<'a> {
    player: Value,
    characters: Vec<CharacterView<'a>>,
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: &'static str,
}

impl ApiError {
    fn bad_request(message: &'static str) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message,
        }
    }

    fn character_not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: "character not found",
        }
    }

    fn backend(error: anyhow::Error) -> Self {
        eprintln!("{error:#}");
        Self {
            status: StatusCode::BAD_GATEWAY,
            message: "could not load profile or card assets",
        }
    }
}

impl From<ProfileError> for ApiError {
    fn from(error: ProfileError) -> Self {
        match error {
            ProfileError::InvalidUid => Self::bad_request("invalid UID"),
            ProfileError::Upstream(status) if status == StatusCode::NOT_FOUND => Self {
                status: StatusCode::NOT_FOUND,
                message: "UID not found",
            },
            ProfileError::Upstream(status) if status == StatusCode::TOO_MANY_REQUESTS => Self {
                status: StatusCode::SERVICE_UNAVAILABLE,
                message: "Enka rate limit reached",
            },
            error => Self::backend(error.into()),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    match dotenvy::dotenv() {
        Ok(_) => {}
        Err(dotenvy::Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("loading .env"),
    }
    let cache = env::var_os("CACHE_DIR").map_or_else(|| PathBuf::from("./cache"), PathBuf::from);
    let offline = matches!(&args.command, Some(Command::Render { offline: true, .. }));
    let client = Client::new(cache, env::var("ENKA_USER_AGENT").ok(), offline)?;

    match args.command {
        Some(Command::Render {
            uid,
            character,
            score_type,
            out,
            ..
        }) => {
            let format = match out
                .extension()
                .and_then(|ext| ext.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("jpg" | "jpeg") => Format::Jpg,
                Some("png") => Format::Png,
                _ => bail!("the output file must end in .jpg, .jpeg, or .png"),
            };
            let profile = client.profile(&uid).await?;
            let catalog = client.catalog().await?;
            let avatar = select(profile, &catalog, &character).context("character not found")?;
            let bytes = card::render(
                &client,
                catalog,
                avatar,
                score_type,
                format,
                DEFAULT_QUALITY,
            )
            .await?;
            tokio::fs::write(&out, bytes)
                .await
                .with_context(|| format!("writing {}", out.display()))?;
        }
        None => {
            let bind = env::var("BIND").unwrap_or_else(|_| "0.0.0.0:8080".to_owned());
            let listener = TcpListener::bind(&bind)
                .await
                .with_context(|| format!("binding to {bind}"))?;
            eprintln!("Listening on {}", listener.local_addr()?);
            axum::serve(listener, app(client)).await?;
        }
    }
    Ok(())
}

fn app(client: Client) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/v1/uid/{uid}", get(profile))
        .route("/v1/uid/{uid}/{file}", get(image))
        .route("/v1/uid/{uid}/{character}/score", get(score))
        .with_state(client)
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn profile(
    State(client): State<Client>,
    Path(uid): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let profile = client.profile(&uid).await?;
    let catalog = client.catalog().await.map_err(ApiError::backend)?;
    let characters = profile
        .avatar_info_list
        .iter()
        .map(|avatar| {
            let metadata = catalog.character(avatar);
            CharacterView {
                id: avatar.avatar_id,
                name: metadata.map_or_else(
                    || avatar.avatar_id.to_string(),
                    |character| character.slug().to_owned(),
                ),
                name_ja: metadata.and_then(|character| {
                    catalog.name("ja", &character.name_text_map_hash.to_string())
                }),
            }
        })
        .collect();
    let view = ProfileView {
        player: profile.player_info,
        characters,
    };
    Ok(Json(
        serde_json::to_value(view).map_err(|error| ApiError::backend(error.into()))?,
    ))
}

async fn score(
    State(client): State<Client>,
    Path((uid, character)): Path<(String, String)>,
    Query(query): Query<ScoreQuery>,
) -> Result<Json<BuildScore>, ApiError> {
    let (avatar, _) = lookup(&client, &uid, &character).await?;
    Ok(Json(score::calculate(&avatar, query.score_type)))
}

async fn image(
    State(client): State<Client>,
    Path((uid, file)): Path<(String, String)>,
    Query(query): Query<ImageQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let character = file
        .strip_suffix(".jpg")
        .filter(|name| !name.is_empty())
        .ok_or_else(ApiError::character_not_found)?;
    let quality = query.quality.unwrap_or(DEFAULT_QUALITY);
    if !(1..=100).contains(&quality) {
        return Err(ApiError::bad_request("quality must be from 1 to 100"));
    }
    let (avatar, catalog) = lookup(&client, &uid, character).await?;
    let bytes = card::render(
        &client,
        catalog,
        avatar,
        query.score_type,
        query.format,
        quality,
    )
    .await
    .map_err(ApiError::backend)?;
    Ok(([(header::CONTENT_TYPE, query.format.content_type())], bytes))
}

async fn lookup(
    client: &Client,
    uid: &str,
    character: &str,
) -> Result<(Avatar, Arc<Catalog>), ApiError> {
    let profile = client.profile(uid).await?;
    let catalog = client.catalog().await.map_err(ApiError::backend)?;
    let avatar = select(profile, &catalog, character).ok_or_else(ApiError::character_not_found)?;
    Ok((avatar, catalog))
}

fn select(profile: Profile, catalog: &Catalog, character: &str) -> Option<Avatar> {
    let id = character.parse::<u32>().ok();
    profile.avatar_info_list.into_iter().find(|avatar| {
        id == Some(avatar.avatar_id)
            || catalog.character(avatar).is_some_and(|metadata| {
                metadata.slug().eq_ignore_ascii_case(character)
                    || catalog
                        .name("en", &metadata.name_text_map_hash.to_string())
                        .is_some_and(|name| name.eq_ignore_ascii_case(character))
            })
    })
}
