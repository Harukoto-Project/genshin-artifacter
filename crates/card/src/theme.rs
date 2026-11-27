use crate::paint::hex;
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};
use tiny_skia::{Color, GradientStop};

static THEMES: LazyLock<Themes> = LazyLock::new(|| {
    serde_json::from_str(include_str!("themes.json")).expect("valid card layout data")
});

#[derive(Deserialize)]
struct Themes {
    characters: HashMap<String, Theme>,
    elements: HashMap<String, Theme>,
    portraits: HashMap<String, Portrait>,
}

#[derive(Deserialize)]
pub struct Theme {
    accent: Option<String>,
    pub angle: f32,
    gradients: Vec<Stop>,
}

#[derive(Deserialize)]
struct Stop {
    color: String,
    ratio: f32,
}

#[derive(Clone, Copy, Deserialize)]
pub struct Portrait {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

impl Theme {
    pub fn select(id: &str, costume: Option<u32>, element: &str) -> &'static Self {
        costume
            .and_then(|id| THEMES.characters.get(&id.to_string()))
            .or_else(|| THEMES.characters.get(id))
            .or_else(|| THEMES.elements.get(element))
            .unwrap_or(&THEMES.elements["Wind"])
    }

    pub fn accent(&self) -> Option<Color> {
        self.accent.as_deref().map(hex)
    }

    pub fn stops(&self) -> Vec<GradientStop> {
        self.gradients
            .iter()
            .map(|stop| GradientStop::new(stop.ratio, hex(&stop.color)))
            .collect()
    }
}

impl Portrait {
    pub fn select(id: &str, costume: Option<u32>) -> Self {
        THEMES
            .portraits
            .get(&costume.map_or_else(|| id.to_owned(), |id| id.to_string()))
            .copied()
            .unwrap_or(Self {
                x: 0.,
                y: 0.,
                scale: 1.,
            })
    }
}
