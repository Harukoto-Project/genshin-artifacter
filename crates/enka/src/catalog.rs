use crate::{Avatar, Client};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;

type Localizations = HashMap<String, HashMap<String, String>>;

pub struct Catalog {
    characters: HashMap<String, Character>,
    names: Localizations,
    legacy_names: Localizations,
    relic_sets: HashMap<u32, RelicSet>,
    affixes: HashMap<u32, Affix>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Character {
    pub element: Option<String>,
    pub consts: Vec<String>,
    pub skill_order: Vec<u32>,
    pub skills: HashMap<u32, String>,
    pub proud_map: HashMap<u32, u32>,
    pub name_text_map_hash: u64,
    pub side_icon_name: String,
    #[serde(default)]
    pub costumes: HashMap<u32, Costume>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Costume {
    pub art: String,
}

impl Character {
    pub fn slug(&self) -> &str {
        let name = self
            .side_icon_name
            .rsplit('/')
            .next()
            .unwrap_or(&self.side_icon_name);
        let name = name.strip_suffix(".png").unwrap_or(name);
        name.strip_prefix("UI_AvatarIcon_Side_").unwrap_or(name)
    }

    pub fn art(&self, costume_id: Option<u32>) -> String {
        costume_id
            .and_then(|id| self.costumes.get(&id))
            .map(|costume| costume.art.clone())
            .unwrap_or_else(|| format!("UI_Gacha_AvatarImg_{}", self.slug()))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Affix {
    pub prop_type: u32,
    pub value: f64,
    pub position: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RelicIndex {
    sets: HashMap<u32, RelicSet>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RelicSet {
    name: String,
}

impl Catalog {
    pub(crate) async fn load(client: &Client) -> Result<Self> {
        let (characters, names, legacy_names, relics, affixes) = tokio::try_join!(
            client.store("gi/avatars.json"),
            client.store("gi/locs.json"),
            client.store("loc.json"),
            client.store("gi/relics.json"),
            client.store("gi/affixes.json")
        )?;
        Ok(Self {
            characters: serde_json::from_slice(&characters).context("decoding Enka avatars")?,
            names: serde_json::from_slice(&names).context("decoding Enka names")?,
            legacy_names: serde_json::from_slice(&legacy_names)
                .context("decoding legacy Enka names")?,
            relic_sets: serde_json::from_slice::<RelicIndex>(&relics)
                .context("decoding Enka relic sets")?
                .sets,
            affixes: serde_json::from_slice(&affixes).context("decoding Enka affixes")?,
        })
    }

    pub fn character(&self, avatar: &Avatar) -> Option<&Character> {
        self.characters
            .get(&format!("{}-{}", avatar.avatar_id, avatar.skill_depot_id))
            .or_else(|| self.characters.get(&avatar.avatar_id.to_string()))
    }

    pub fn name(&self, language: &str, hash: &str) -> Option<&str> {
        self.names
            .get(language)
            .and_then(|names| names.get(hash))
            .or_else(|| {
                self.legacy_names
                    .get(language)
                    .and_then(|names| names.get(hash))
            })
            .map(String::as_str)
    }

    pub fn set_name(&self, id: u32, flat_hash: Option<&str>) -> Option<&str> {
        self.relic_sets
            .get(&id)
            .and_then(|set| self.name("ja", &set.name))
            .or_else(|| self.name("ja", flat_hash?))
    }

    pub fn affix(&self, id: u32) -> Option<&Affix> {
        self.affixes.get(&id)
    }
}
