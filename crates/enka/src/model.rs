use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub player_info: Value,
    #[serde(default)]
    pub avatar_info_list: Vec<Avatar>,
    pub ttl: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Avatar {
    pub avatar_id: u32,
    #[serde(default)]
    pub skill_depot_id: u32,
    pub costume_id: Option<u32>,
    #[serde(default)]
    prop_map: BTreeMap<u32, Property>,
    #[serde(default)]
    fight_prop_map: BTreeMap<u32, f64>,
    #[serde(default)]
    pub skill_level_map: BTreeMap<u32, u32>,
    #[serde(default)]
    pub proud_skill_extra_level_map: BTreeMap<u32, u32>,
    #[serde(default)]
    pub talent_id_list: Vec<u32>,
    #[serde(default)]
    pub equip_list: Vec<Equipment>,
    #[serde(default)]
    fetter_info: FetterInfo,
}

impl Avatar {
    pub fn level(&self) -> u32 {
        self.prop_map
            .get(&4001)
            .and_then(|property| property.val.as_deref().or(property.ival.as_deref()))
            .and_then(|value| value.parse().ok())
            .unwrap_or_default()
    }

    pub fn friendship(&self) -> u32 {
        self.fetter_info.exp_level
    }

    pub fn fight(&self, id: u32) -> f64 {
        self.fight_prop_map.get(&id).copied().unwrap_or_default()
    }

    pub fn weapon(&self) -> Option<&Equipment> {
        self.equip_list.iter().find(|item| item.weapon.is_some())
    }

    pub fn artifacts(&self) -> impl Iterator<Item = (ArtifactSlot, &Equipment)> {
        ArtifactSlot::ALL.into_iter().filter_map(|slot| {
            self.equip_list
                .iter()
                .find(|item| item.flat.equip_type == Some(slot) && item.reliquary.is_some())
                .map(|item| (slot, item))
        })
    }
}

#[derive(Debug, Deserialize)]
struct Property {
    val: Option<String>,
    ival: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FetterInfo {
    exp_level: u32,
}

#[derive(Debug, Deserialize)]
pub struct Equipment {
    pub weapon: Option<Weapon>,
    pub reliquary: Option<Reliquary>,
    pub flat: EquipmentInfo,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EquipmentInfo {
    pub icon: String,
    pub rank_level: u8,
    #[serde(default)]
    pub name_text_map_hash: String,
    pub set_name_text_map_hash: Option<String>,
    pub set_id: Option<u32>,
    pub equip_type: Option<ArtifactSlot>,
    pub reliquary_mainstat: Option<Stat>,
    #[serde(default)]
    pub reliquary_substats: Vec<Stat>,
    #[serde(default)]
    pub weapon_stats: Vec<Stat>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Weapon {
    pub level: u32,
    #[serde(default)]
    affix_map: BTreeMap<u32, u32>,
}

impl Weapon {
    pub fn refinement(&self) -> u32 {
        1 + self.affix_map.values().next().copied().unwrap_or_default()
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reliquary {
    pub level: u32,
    #[serde(default)]
    pub append_prop_id_list: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all(serialize = "lowercase"))]
pub enum ArtifactSlot {
    #[serde(rename(deserialize = "EQUIP_BRACER"))]
    Flower,
    #[serde(rename(deserialize = "EQUIP_NECKLACE"))]
    Plume,
    #[serde(rename(deserialize = "EQUIP_SHOES"))]
    Sands,
    #[serde(rename(deserialize = "EQUIP_RING"))]
    Goblet,
    #[serde(rename(deserialize = "EQUIP_DRESS"))]
    Circlet,
}

impl ArtifactSlot {
    pub const ALL: [Self; 5] = [
        Self::Flower,
        Self::Plume,
        Self::Sands,
        Self::Goblet,
        Self::Circlet,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stat {
    #[serde(rename = "appendPropId", alias = "mainPropId")]
    pub prop: String,
    #[serde(rename = "statValue")]
    pub value: f64,
}
