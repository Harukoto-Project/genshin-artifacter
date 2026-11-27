mod assets;
mod layout;
mod paint;
mod property;
mod theme;

use anyhow::{Context, Result, ensure};
use assets::{Assets, Encoded};
use enka::{Avatar, Catalog, Client};
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use layout::Build;
use score::Basis;
use serde::Deserialize;
use std::sync::Arc;
use tiny_skia::Pixmap;

pub const WIDTH: u32 = 1920;
pub const HEIGHT: u32 = 1080;

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    #[serde(alias = "jpeg")]
    Jpg,
    Png,
}

impl Format {
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Jpg => "image/jpeg",
            Self::Png => "image/png",
        }
    }
}

pub async fn render(
    client: &Client,
    catalog: Arc<Catalog>,
    avatar: Avatar,
    basis: Basis,
    format: Format,
    quality: u8,
) -> Result<Vec<u8>> {
    ensure!(
        (1..=100).contains(&quality),
        "quality must be from 1 to 100"
    );
    let required = Build::new(&avatar, &catalog, basis)?.required_assets();
    let encoded = Encoded::fetch(client, required).await?;
    tokio::task::spawn_blocking(move || {
        let build = Build::new(&avatar, &catalog, basis)?;
        let assets = Assets::decode(encoded)?;
        let canvas = build.draw(&assets)?;
        encode(canvas, format, quality)
    })
    .await
    .context("card renderer task failed")?
}

fn encode(canvas: Pixmap, format: Format, quality: u8) -> Result<Vec<u8>> {
    let rgb: Vec<_> = canvas
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| pixel[..3].iter().copied())
        .collect();
    let mut bytes = Vec::new();
    match format {
        Format::Jpg => {
            let mut encoder = Encoder::new(&mut bytes, quality);
            encoder.set_sampling_factor(SamplingFactor::F_2_2);
            encoder.encode(&rgb, WIDTH as u16, HEIGHT as u16, ColorType::Rgb)?;
        }
        Format::Png => {
            PngEncoder::new(&mut bytes).write_image(
                &rgb,
                WIDTH,
                HEIGHT,
                ExtendedColorType::Rgb8,
            )?;
        }
    }
    Ok(bytes)
}
