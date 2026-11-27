use enka::{ArtifactSlot, Avatar, Stat};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Basis {
    #[default]
    Auto,
    Atk,
    Hp,
    Def,
    Em,
    Er,
    None,
}

impl Basis {
    pub fn resolve(self, avatar_id: u32) -> Self {
        if self != Self::Auto {
            return self;
        }

        match avatar_id.checked_sub(10_000_000) {
            Some(
                14 | 30 | 32 | 39 | 46 | 54 | 60 | 61 | 68 | 70 | 72 | 74 | 77 | 79 | 82 | 86 | 87
                | 89 | 90 | 95 | 102 | 112 | 115 | 125 | 133,
            ) => Self::Hp,
            Some(34 | 38 | 44 | 55 | 57 | 64 | 94 | 100 | 103 | 126 | 130) => Self::Def,
            Some(23 | 24 | 25 | 41 | 52 | 76 | 105 | 121) => Self::Er,
            Some(
                6 | 22 | 43 | 47 | 50 | 53 | 65 | 69 | 71 | 73 | 78 | 81 | 97 | 107 | 109 | 113
                | 119 | 122 | 136,
            ) => Self::Em,
            _ => Self::Atk,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto | Self::Atk => "攻撃力%",
            Self::Hp => "HP%",
            Self::Def => "防御力%",
            Self::Em => "元素熟知",
            Self::Er => "チャージ効率",
            Self::None => "率ダメのみ",
        }
    }

    fn prop(self) -> Option<&'static str> {
        match self {
            Self::Auto | Self::Atk => Some("FIGHT_PROP_ATTACK_PERCENT"),
            Self::Hp => Some("FIGHT_PROP_HP_PERCENT"),
            Self::Def => Some("FIGHT_PROP_DEFENSE_PERCENT"),
            Self::Em => Some("FIGHT_PROP_ELEMENT_MASTERY"),
            Self::Er => Some("FIGHT_PROP_CHARGE_EFFICIENCY"),
            Self::None => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum Tier {
    B,
    A,
    S,
    SS,
}

impl Tier {
    pub fn label(self) -> &'static str {
        match self {
            Self::B => "B",
            Self::A => "A",
            Self::S => "S",
            Self::SS => "SS",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PieceScore {
    pub slot: ArtifactSlot,
    pub score: f64,
    pub tier: Tier,
}

#[derive(Debug, Serialize)]
pub struct BuildScore {
    pub basis: Basis,
    pub total: f64,
    pub tier: Tier,
    pub pieces: Vec<PieceScore>,
}

pub fn calculate(avatar: &Avatar, basis: Basis) -> BuildScore {
    let basis = basis.resolve(avatar.avatar_id);
    let pieces = avatar
        .artifacts()
        .map(|(slot, artifact)| piece(slot, &artifact.flat.reliquary_substats, basis))
        .collect::<Vec<_>>();
    summarize(pieces, basis)
}

fn summarize(pieces: Vec<PieceScore>, basis: Basis) -> BuildScore {
    let total = round(pieces.iter().map(|piece| piece.score).sum());
    BuildScore {
        basis,
        total,
        tier: tier(total, [180., 200., 220.]),
        pieces,
    }
}

pub fn piece(slot: ArtifactSlot, substats: &[Stat], basis: Basis) -> PieceScore {
    let raw = substats
        .iter()
        .map(|stat| match stat.prop.as_str() {
            "FIGHT_PROP_CRITICAL" => stat.value * 2.,
            "FIGHT_PROP_CRITICAL_HURT" => stat.value,
            prop if Some(prop) == basis.prop() => {
                stat.value * if basis == Basis::Em { 0.25 } else { 1. }
            }
            _ => 0.,
        })
        .sum();
    let thresholds = match slot {
        ArtifactSlot::Flower | ArtifactSlot::Plume => [40., 45., 50.],
        ArtifactSlot::Sands => [35., 40., 45.],
        ArtifactSlot::Goblet => [37., 40., 45.],
        ArtifactSlot::Circlet => [30., 35., 40.],
    };
    PieceScore {
        slot,
        score: round(raw),
        tier: tier(raw, thresholds),
    }
}

fn round(value: f64) -> f64 {
    (value * 10. + 0.5).floor() / 10.
}

fn tier(value: f64, [a, s, ss]: [f64; 3]) -> Tier {
    if value >= ss {
        Tier::SS
    } else if value >= s {
        Tier::S
    } else if value >= a {
        Tier::A
    } else {
        Tier::B
    }
}

impl std::str::FromStr for Basis {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "auto" => Ok(Self::Auto),
            "atk" => Ok(Self::Atk),
            "hp" => Ok(Self::Hp),
            "def" => Ok(Self::Def),
            "em" => Ok(Self::Em),
            "er" => Ok(Self::Er),
            "none" => Ok(Self::None),
            _ => Err("expected auto, atk, hp, def, em, er, or none"),
        }
    }
}
