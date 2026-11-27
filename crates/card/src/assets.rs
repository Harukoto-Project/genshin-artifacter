use crate::paint::Typeface;
use anyhow::{Context, Result};
use enka::Client;
use futures::{StreamExt, TryStreamExt, stream};
use std::collections::{HashMap, HashSet};
use tiny_skia::{IntSize, Pixmap};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Asset {
    Ui(String),
    Icon(String),
}

impl Asset {
    pub fn ui(path: impl Into<String>) -> Self {
        Self::Ui(path.into())
    }

    pub fn icon(path: impl Into<String>) -> Self {
        Self::Icon(path.into())
    }

    pub fn prop(prop: &str) -> Option<Self> {
        (crate::property::label(prop) != prop).then(|| Self::ui(format!("props/{prop}.webp")))
    }

    pub fn tier(tier: score::Tier) -> Self {
        Self::ui(format!("tiers/{}.png", tier.label()))
    }

    async fn fetch(&self, client: &Client) -> Result<Vec<u8>> {
        match self {
            Self::Ui(path) => client.jabrek(&format!("ui/{path}")).await,
            Self::Icon(path) => client.icon(path).await,
        }
    }
}

pub struct Encoded {
    font: Vec<u8>,
    images: Vec<(Asset, Vec<u8>)>,
}

impl Encoded {
    pub async fn fetch(client: &Client, assets: Vec<Asset>) -> Result<Self> {
        let images = stream::iter(assets.into_iter().collect::<HashSet<_>>())
            .map(|asset| async move {
                let bytes = asset.fetch(client).await?;
                Ok::<_, anyhow::Error>((asset, bytes))
            })
            .buffer_unordered(12)
            .try_collect();
        let (font, images) = tokio::try_join!(client.jabrek("fonts/ja-jp.woff2"), images)?;
        Ok(Self { font, images })
    }
}

pub struct Assets {
    pub font: Typeface,
    images: HashMap<Asset, Pixmap>,
}

impl Assets {
    pub fn decode(encoded: Encoded) -> Result<Self> {
        let font = Typeface::from_woff2(&encoded.font)?;
        let images = encoded
            .images
            .into_iter()
            .map(|(asset, bytes)| {
                let pixmap = decode_image(&bytes).with_context(|| format!("loading {asset:?}"))?;
                Ok((asset, pixmap))
            })
            .collect::<Result<_>>()?;
        Ok(Self { font, images })
    }

    pub fn image(&self, asset: &Asset) -> &Pixmap {
        &self.images[asset]
    }
}

fn decode_image(bytes: &[u8]) -> Result<Pixmap> {
    let image = image::load_from_memory(bytes)?.into_rgba8();
    let size = IntSize::from_wh(image.width(), image.height()).context("empty image")?;
    let mut pixels = image.into_raw();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
    Pixmap::from_vec(pixels, size).context("invalid image size")
}
