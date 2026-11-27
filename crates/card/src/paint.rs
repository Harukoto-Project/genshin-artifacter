use ab_glyph::{Font, FontVec, Glyph, GlyphId, PxScale, point};
use anyhow::{Context, Result};
use rustybuzz::{Face, GlyphBuffer, UnicodeBuffer};
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LinearGradient, Paint, PathBuilder, Pattern,
    Pixmap, Point, Rect, SpreadMode, Stroke, Transform,
};

pub const WHITE: Color = Color::WHITE;

pub fn hex(value: &str) -> Color {
    let value = value.strip_prefix('#').unwrap_or(value);
    let number = u32::from_str_radix(value, 16).expect("valid layout color");
    let [r, g, b, a] = if value.len() == 6 {
        (number << 8 | 255).to_be_bytes()
    } else {
        number.to_be_bytes()
    };
    Color::from_rgba8(r, g, b, a)
}

pub fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_xywh(x, y, width, height).expect("valid layout rectangle")
}

pub fn gradient(canvas: &mut Pixmap, angle: f32, stops: Vec<GradientStop>) {
    let width = canvas.width() as f32;
    let height = canvas.height() as f32;
    let [x, y] = [width / 2., height / 2.];
    let (sin, cos) = angle.to_radians().sin_cos();
    let length = if sin.abs() < 1e-6 {
        y / cos.abs()
    } else if cos.abs() < 1e-6 {
        x / sin.abs()
    } else {
        (x / sin.abs()).max(y / cos.abs())
    };
    let [dx, dy] = [sin * length, cos * length];
    let paint = Paint {
        shader: LinearGradient::new(
            Point::from_xy(x - dx, y - dy),
            Point::from_xy(x + dx, y + dy),
            stops,
            SpreadMode::Pad,
            Transform::identity(),
        )
        .expect("valid layout gradient"),
        ..Paint::default()
    };
    canvas.fill_rect(
        rect(0., 0., width, height),
        &paint,
        Transform::identity(),
        None,
    );
}

pub fn sprite(canvas: &mut Pixmap, image: &Pixmap, destination: Rect) {
    sprite_crop(
        canvas,
        image,
        rect(0., 0., image.width() as f32, image.height() as f32),
        destination,
        1.,
    );
}

pub fn sprite_crop(
    canvas: &mut Pixmap,
    image: &Pixmap,
    source: Rect,
    destination: Rect,
    alpha: f32,
) {
    let [sx, sy] = [
        destination.width() / source.width(),
        destination.height() / source.height(),
    ];
    let transform = Transform::from_row(
        sx,
        0.,
        0.,
        sy,
        destination.x() - source.x() * sx,
        destination.y() - source.y() * sy,
    );
    let paint = Paint {
        shader: Pattern::new(
            image.as_ref(),
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            alpha,
            transform,
        ),
        anti_alias: false,
        ..Paint::default()
    };
    canvas.fill_rect(destination, &paint, Transform::identity(), None);
}

pub fn rounded_box(canvas: &mut Pixmap, area: Rect, radius: f32, color: Color) {
    let (x, y, right, bottom) = (area.left(), area.top(), area.right(), area.bottom());
    let r = radius;
    let q = r * (1. - 0.552_284_8);
    let mut path = PathBuilder::new();
    path.move_to(x + r, y);
    path.line_to(right - r, y);
    path.cubic_to(right - q, y, right, y + q, right, y + r);
    path.line_to(right, bottom - r);
    path.cubic_to(right, bottom - q, right - q, bottom, right - r, bottom);
    path.line_to(x + r, bottom);
    path.cubic_to(x + q, bottom, x, bottom - q, x, bottom - r);
    path.line_to(x, y + r);
    path.cubic_to(x, y + q, x + q, y, x + r, y);
    path.close();
    let path = path.finish().expect("valid rounded rectangle");
    let mut paint = Paint::default();
    paint.set_color(color);
    canvas.stroke_path(
        &path,
        &paint,
        &Stroke::default(),
        Transform::identity(),
        None,
    );
    canvas.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

pub struct Typeface {
    font: FontVec,
    units_per_em: f32,
    middle_baseline: f32,
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

impl Typeface {
    pub fn from_woff2(bytes: &[u8]) -> Result<Self> {
        let ttf =
            woff2_patched::convert_woff2_to_ttf(&mut &*bytes).context("decoding card font")?;
        let font = FontVec::try_from_vec(ttf).context("opening card font")?;
        let face = Face::from_slice(font.as_slice(), 0).context("opening font layout tables")?;
        let units_per_em = f32::from(face.units_per_em() as u16);
        let ascender = face
            .typographic_ascender()
            .unwrap_or_else(|| face.ascender());
        let descender = face
            .typographic_descender()
            .unwrap_or_else(|| face.descender());
        let middle_baseline = (f32::from(ascender) + f32::from(descender)) / (2. * units_per_em);
        Ok(Self {
            font,
            units_per_em,
            middle_baseline,
        })
    }

    fn shape(&self, text: &str) -> GlyphBuffer {
        let face = Face::from_slice(self.font.as_slice(), 0).expect("validated font");
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        rustybuzz::shape(&face, &[], buffer)
    }

    pub fn width(&self, text: &str, size: f32) -> f32 {
        size / self.units_per_em * advance(&self.shape(text))
    }

    pub fn draw(
        &self,
        canvas: &mut Pixmap,
        text: &str,
        position: (f32, f32),
        size: f32,
        align: Align,
        color: Color,
    ) {
        let (mut x, y) = position;
        let shaped = self.shape(text);
        let factor = size / self.units_per_em;
        let width = advance(&shaped) * factor;
        x -= match align {
            Align::Left => 0.,
            Align::Center => width / 2.,
            Align::Right => width,
        };
        let scale = PxScale::from(self.font.height_unscaled() * factor);
        let baseline = y + size * self.middle_baseline;
        let stride = canvas.width() as usize;
        let height = canvas.height() as i32;
        let pixels = canvas.data_mut();
        let [red, green, blue] =
            [color.red(), color.green(), color.blue()].map(|value| value * 255.);
        for (info, position) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            let glyph = Glyph {
                id: GlyphId(info.glyph_id as u16),
                scale,
                position: point(
                    x + position.x_offset as f32 * factor,
                    baseline - position.y_offset as f32 * factor,
                ),
            };
            x += position.x_advance as f32 * factor;
            if let Some(outline) = self.font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|dx, dy, coverage| {
                    let x = bounds.min.x as i32 + dx as i32;
                    let y = bounds.min.y as i32 + dy as i32;
                    if x < 0 || x as usize >= stride || y < 0 || y >= height {
                        return;
                    }
                    let alpha = coverage.clamp(0., 1.) * color.alpha();
                    let offset = (y as usize * stride + x as usize) * 4;
                    for (pixel, channel) in pixels[offset..offset + 4]
                        .iter_mut()
                        .zip([red, green, blue, 255.])
                    {
                        *pixel = (f32::from(*pixel) * (1. - alpha) + channel * alpha).round() as u8;
                    }
                });
            }
        }
    }

    pub fn constrained_size(&self, text: &str, size: f32, limit: f32) -> f32 {
        if self.width(text, size) > limit {
            limit / text.encode_utf16().count() as f32
        } else {
            size
        }
    }
}

fn advance(glyphs: &GlyphBuffer) -> f32 {
    glyphs
        .glyph_positions()
        .iter()
        .map(|position| position.x_advance)
        .sum::<i32>() as f32
}
