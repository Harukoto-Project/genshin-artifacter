use crate::{
    HEIGHT, WIDTH,
    assets::{Asset, Assets},
    paint::{self, Align, WHITE, hex, rect},
    property::{self, display, integer, label},
    theme::{Portrait, Theme},
};
use anyhow::{Context, Result};
use enka::{Avatar, Catalog, Character, Equipment, Stat};
use score::{Basis, BuildScore, PieceScore};
use tiny_skia::{Color, Mask, MaskType, Pixmap};

const STATS: [(u32, &str); 7] = [
    (2000, "FIGHT_PROP_HP"),
    (2001, "FIGHT_PROP_ATTACK"),
    (2002, "FIGHT_PROP_DEFENSE"),
    (28, "FIGHT_PROP_ELEMENT_MASTERY"),
    (20, "FIGHT_PROP_CRITICAL"),
    (22, "FIGHT_PROP_CRITICAL_HURT"),
    (23, "FIGHT_PROP_CHARGE_EFFICIENCY"),
];

const ROLL_LABELS: [&str; 4] = ["低", "中", "高", "最大"];
const ROLL_COLORS: [(&str, &str); 4] = [
    ("ffffff70", "ffffff15"),
    ("e7c99180", "e7c99115"),
    ("deb76cb7", "deb76c1f"),
    ("deb76ccc", "deb76c22"),
];
const ROLL_ACCENT: [f32; 4] = [0.4, 0.55, 0.7, 0.9];

pub struct Build<'a> {
    avatar: &'a Avatar,
    catalog: &'a Catalog,
    character: &'a Character,
    score: BuildScore,
    art: Asset,
    element: &'a str,
    theme: &'static Theme,
    portrait: Portrait,
    damage: (u32, &'static str),
}

impl<'a> Build<'a> {
    pub fn new(avatar: &'a Avatar, catalog: &'a Catalog, basis: Basis) -> Result<Self> {
        let character = catalog
            .character(avatar)
            .context("character metadata unavailable")?;
        let id = if matches!(avatar.avatar_id, 10000005 | 10000007 | 10000117 | 10000118) {
            format!("{}-{}", avatar.avatar_id, avatar.skill_depot_id)
        } else {
            avatar.avatar_id.to_string()
        };
        let element = character.element.as_deref().unwrap_or("Wind");
        let element_id = match element {
            "Fire" => 40,
            "Electric" => 41,
            "Water" => 42,
            "Grass" => 43,
            "Rock" => 45,
            "Ice" => 46,
            _ => 44,
        };
        let damage_id = if (40..=46).all(|id| avatar.fight(30) > avatar.fight(id)) {
            30
        } else {
            element_id
        };
        Ok(Self {
            avatar,
            catalog,
            character,
            score: score::calculate(avatar, basis),
            art: Asset::icon(character.art(avatar.costume_id)),
            element,
            theme: Theme::select(&id, avatar.costume_id, element),
            portrait: Portrait::select(&id, avatar.costume_id),
            damage: (damage_id, property::damage(damage_id)),
        })
    }

    pub fn required_assets(&self) -> Vec<Asset> {
        let mut assets = vec![
            self.art.clone(),
            Asset::ui("cards/background.png"),
            Asset::ui("masks/CharacterMask.png"),
            Asset::ui("masks/Shadow.png"),
            Asset::ui("masks/Love.png"),
            Asset::ui("masks/TalentBack.png"),
            Asset::tier(self.score.tier),
        ];
        assets.extend(Asset::prop(self.damage.1));
        assets.extend(self.skill_icons().map(|(_, icon)| Asset::icon(icon)));
        for (index, icon) in self.character.consts.iter().enumerate() {
            assets.push(self.const_frame(index));
            if self.const_unlocked(index) {
                assets.push(Asset::icon(icon));
            }
        }
        if let Some(weapon) = self.avatar.weapon() {
            assets.push(Asset::icon(&weapon.flat.icon));
            assets.push(Asset::ui(format!(
                "rarities/{}.png",
                weapon.flat.rank_level
            )));
            assets.extend(
                weapon
                    .flat
                    .weapon_stats
                    .iter()
                    .filter_map(|stat| Asset::prop(&stat.prop)),
            );
        }
        for ((_, artifact), piece) in self.avatar.artifacts().zip(&self.score.pieces) {
            assets.push(Asset::icon(&artifact.flat.icon));
            assets.push(Asset::tier(piece.tier));
            assets.extend(
                artifact
                    .flat
                    .reliquary_mainstat
                    .iter()
                    .chain(&artifact.flat.reliquary_substats)
                    .filter_map(|stat| Asset::prop(&stat.prop)),
            );
        }
        assets
    }

    pub fn draw(&self, assets: &Assets) -> Result<Pixmap> {
        let mut card = Card {
            canvas: Pixmap::new(WIDTH, HEIGHT).context("allocating card")?,
            assets,
        };
        self.background(&mut card)?;
        self.fight_stats(&mut card);
        self.sets(&mut card);
        self.character(&mut card);
        if let Some(weapon) = self.avatar.weapon() {
            self.weapon(&mut card, weapon);
        }
        self.overall_score(&mut card);
        for ((_, artifact), piece) in self.avatar.artifacts().zip(&self.score.pieces) {
            self.artifact(&mut card, artifact, piece);
        }
        Ok(card.canvas)
    }

    fn background(&self, card: &mut Card<'_>) -> Result<()> {
        paint::gradient(&mut card.canvas, self.theme.angle, self.theme.stops());
        card.template("cards/background.png");

        let mut art = Pixmap::new(WIDTH, HEIGHT).context("allocating portrait layer")?;
        let mut mask = Pixmap::new(WIDTH, HEIGHT).context("allocating portrait mask")?;
        let Portrait { x, y, scale } = self.portrait;
        paint::sprite(
            &mut art,
            card.assets.image(&self.art),
            rect(-380. + x, -42. + y, 1536. * scale, 768. * scale),
        );
        paint::sprite(
            &mut mask,
            card.assets.image(&Asset::ui("masks/CharacterMask.png")),
            rect(-206., 0., 1254., 724.),
        );
        art.apply_mask(&Mask::from_pixmap(mask.as_ref(), MaskType::Alpha));
        paint::sprite(
            &mut card.canvas,
            &art,
            rect(0., 0., WIDTH as f32, HEIGHT as f32),
        );
        card.template("masks/Shadow.png");
        Ok(())
    }

    fn skill_icons(&self) -> impl Iterator<Item = (usize, &str)> {
        self.character
            .skill_order
            .iter()
            .take(3)
            .enumerate()
            .filter_map(|(index, id)| Some((index, self.character.skills.get(id)?.as_str())))
    }

    fn const_unlocked(&self, index: usize) -> bool {
        index < self.avatar.talent_id_list.len()
    }

    fn const_frame(&self, index: usize) -> Asset {
        let lock = if self.const_unlocked(index) {
            ""
        } else {
            "LOCK"
        };
        Asset::ui(format!("consts/{}{lock}.png", self.element))
    }

    fn character(&self, card: &mut Card<'_>) {
        let name = self
            .catalog
            .name("ja", &self.character.name_text_map_hash.to_string())
            .unwrap_or_else(|| self.character.slug());
        card.left(name, 32., 46., 48.);
        let level = self.avatar.level();
        card.left(&format!("Lv.{level}"), 38., 90., 25.);
        let dx = if level >= 100 { 10. } else { 0. };
        card.panel(rect(115. + dx, 76., 64., 30.));
        card.sprite(
            &Asset::ui("masks/Love.png"),
            rect(118. + dx, 80., 27.2, 22.4),
        );
        card.text(
            &self.avatar.friendship().to_string(),
            (158. + dx, 90.),
            25.,
            Align::Center,
            WHITE,
        );

        for frame in [328., 434., 540.] {
            card.sprite(
                &Asset::ui("masks/TalentBack.png"),
                rect(15., frame, 149. * 0.67, 91.79),
            );
        }
        for (index, icon) in self.skill_icons() {
            let id = self.character.skill_order[index];
            let Some(level) = self.avatar.skill_level_map.get(&id) else {
                continue;
            };
            let bonus = self
                .character
                .proud_map
                .get(&id)
                .and_then(|proud| self.avatar.proud_skill_extra_level_map.get(proud))
                .copied()
                .unwrap_or_default();
            let color = if bonus > 0 { hex("00DCFF") } else { WHITE };
            card.sprite(
                &Asset::icon(icon),
                rect(40., [350., 454., 559.][index], 51.2, 51.2),
            );
            card.text(
                &format!("Lv.{}", level + bonus),
                (66., [408., 513., 618.][index]),
                17.,
                Align::Center,
                color,
            );
        }

        for (index, icon) in self.character.consts.iter().enumerate() {
            let dy = 93. * index as f32;
            card.sprite(&self.const_frame(index), rect(684., 82. + dy, 86.9, 89.1));
            if self.const_unlocked(index) {
                card.sprite(&Asset::icon(icon), rect(698., 96. + dy, 55.3, 56.7));
            }
        }
    }

    fn fight_stats(&self, card: &mut Card<'_>) {
        for (index, (id, prop)) in STATS.into_iter().enumerate() {
            let value = self.avatar.fight(id) * if property::percent(prop) { 100. } else { 1. };
            card.right(&display(prop, value), 1360., 80. + 70. * index as f32, 26.);
        }
        let accent = self.theme.accent().unwrap_or_else(|| hex("1df57b"));
        for (base_id, total_id, y) in [(1, 2000, 105.), (4, 2001, 175.), (7, 2002, 245.)] {
            let base = self.avatar.fight(base_id);
            let bonus = format!(" +{}", integer(self.avatar.fight(total_id) - base));
            let width = card.width(&bonus, 12.);
            card.right(&integer(base), 1360. - width, y, 12.);
            card.text(&bonus, (1360., y), 12., Align::Right, accent);
        }
    }

    fn weapon(&self, card: &mut Card<'_>, equipment: &Equipment) {
        let Some(weapon) = &equipment.weapon else {
            return;
        };
        card.panel(rect(1430., 44., 40., 28.));
        card.panel(rect(1584., 80., 76., 28.));
        card.text(
            &format!("R{}", weapon.refinement()),
            (1450., 58.5),
            24.,
            Align::Center,
            WHITE,
        );
        let name = self
            .catalog
            .name("ja", &equipment.flat.name_text_map_hash)
            .unwrap_or(&equipment.flat.icon);
        let length = name.encode_utf16().count() as f32;
        let size = if 300. / length > 26. { 26. } else { length };
        card.left(name, 1582., 60., size);
        card.text(
            &format!("LV.{}", weapon.level),
            (1622., 94.),
            23.,
            Align::Center,
            WHITE,
        );
        for (index, stat) in equipment.flat.weapon_stats.iter().enumerate() {
            let dy = 40. * index as f32;
            let text = format!("{}  {}", label(&stat.prop), display(&stat.prop, stat.value));
            card.left(&text, 1626., 135. + dy, 23.);
        }
        card.sprite(
            &Asset::icon(&equipment.flat.icon),
            rect(1430., 50., 128., 128.),
        );
        card.sprite(
            &Asset::ui(format!("rarities/{}.png", equipment.flat.rank_level)),
            rect(1420., 172., 153., 33.),
        );
        for (index, stat) in equipment.flat.weapon_stats.iter().enumerate() {
            card.prop_icon(&stat.prop, rect(1600., 125. + 40. * index as f32, 23., 23.));
        }
    }

    fn sets(&self, card: &mut Card<'_>) {
        let mut sets: Vec<(u32, Option<&str>, usize)> = Vec::new();
        for (_, artifact) in self.avatar.artifacts() {
            let Some(id) = artifact.flat.set_id.filter(|&id| id != 0) else {
                continue;
            };
            if let Some(existing) = sets.iter_mut().find(|set| set.0 == id) {
                existing.2 += 1;
            } else {
                sets.push((id, artifact.flat.set_name_text_map_hash.as_deref(), 1));
            }
        }
        sets.retain(|set| set.2 >= 2);
        let positions: &[(f32, f32)] = match sets.len() {
            1 => &[(280., 267.)],
            2 => &[(258., 246.), (294., 280.)],
            _ => &[],
        };
        let accent = self.theme.accent().unwrap_or_else(|| hex("1df57b"));
        for ((id, hash, count), &(y, box_y)) in sets.into_iter().zip(positions) {
            if let Some(name) = self.catalog.set_name(id, hash) {
                let size = card.assets.font.constrained_size(name, 23., 250.);
                card.text(name, (1536., y), size, Align::Left, accent);
            }
            card.panel(rect(1820., box_y, 40., 28.));
            card.text(
                if count >= 4 { "4" } else { "2" },
                (1840., box_y + 14.),
                23.,
                Align::Center,
                WHITE,
            );
        }
    }

    fn overall_score(&self, card: &mut Card<'_>) {
        let (id, prop) = self.damage;
        card.prop_icon(prop, rect(802., 550., 40., 40.));
        card.left(label(prop), 860., 570., 26.);
        card.right(
            &display(prop, self.avatar.fight(id) * 100.),
            1360.,
            570.,
            26.,
        );
        card.sprite(&Asset::tier(self.score.tier), rect(1807., 345., 60., 60.));
        card.text(
            &self.score.total.to_string(),
            (1650., 465.),
            75.,
            Align::Center,
            WHITE,
        );
        card.right(self.score.basis.label(), 1868., 600., 24.);
    }

    fn artifact(&self, card: &mut Card<'_>, artifact: &Equipment, piece: &PieceScore) {
        let dx = 373. * piece.slot.index() as f32;
        let art = card.assets.image(&Asset::icon(&artifact.flat.icon));
        let x = 37. * art.width() as f32 / 180.;
        let y = 45. * art.height() as f32 / 180.;
        paint::sprite_crop(
            &mut card.canvas,
            art,
            rect(x, y, art.width() as f32 - x, art.height() as f32 - y),
            rect(30. + dx, 648., 268., 268.),
            0.6,
        );
        if let Some(stat) = &artifact.flat.reliquary_mainstat {
            let name = label(&stat.prop);
            card.right(name, 378. + dx, 673., 29.);
            card.prop_icon(
                &stat.prop,
                rect(340. - card.width(name, 29.) + dx, 656., 35., 35.),
            );
            card.right(&display(&stat.prop, stat.value), 378. + dx, 720., 49.);
        }
        if let Some(reliquary) = &artifact.reliquary {
            card.panel(rect(330. + dx, 750., 50., 30.));
            card.text(
                &format!("+{}", reliquary.level.saturating_sub(1)),
                (355. + dx, 766.),
                21.,
                Align::Center,
                WHITE,
            );
            for (index, stat) in artifact.flat.reliquary_substats.iter().take(4).enumerate() {
                let y = 824. + 50. * index as f32;
                card.prop_icon(&stat.prop, rect(44. + dx, y - 12., 30., 30.));
                card.left(label(&stat.prop), 78. + dx, y, 25.);
                card.right(&display(&stat.prop, stat.value), 378. + dx, y, 25.);
                self.rolls(
                    card,
                    stat,
                    &reliquary.append_prop_id_list,
                    380. + dx,
                    y + 26.,
                );
            }
        }
        let number = piece.score.to_string();
        card.sprite(&Asset::tier(piece.tier), rect(85. + dx, 1012., 44., 44.));
        card.right(&number, 380. + dx, 1036., 36.);
        card.text(
            "Score",
            (350. - card.width(&number, 27.) + dx, 1040.),
            27.,
            Align::Right,
            hex("999999"),
        );
    }

    fn rolls(&self, card: &mut Card<'_>, stat: &Stat, ids: &[u32], mut x: f32, y: f32) {
        let rolls: Vec<_> = ids
            .iter()
            .rev()
            .filter_map(|id| self.catalog.affix(*id))
            .filter(|affix| property::affix_prop(affix.prop_type) == Some(stat.prop.as_str()))
            .collect();
        let (gap, inset) = if rolls.len() >= 6 { (5., 3.) } else { (8., 4.) };
        for (index, roll) in rolls.into_iter().enumerate() {
            if index > 0 {
                card.text("+", (x, y), 11., Align::Right, hex("ffffff60"));
                x -= card.width("+", 11.) + gap;
            }
            let rank = roll.position.saturating_sub(1).min(3);
            let label = ROLL_LABELS[rank];
            let width = card.width(label, 10.) + 6.;
            let colors = self.roll_colors(rank);
            x -= width;
            paint::rounded_box(&mut card.canvas, rect(x, y - 7., width, 14.), 2., colors.1);
            card.text(label, (x + width / 2., y), 11., Align::Center, colors.0);
            let value = if property::percent(&stat.prop) {
                property::rounded_tenth(roll.value * 100.).to_string()
            } else {
                integer(roll.value)
            };
            x -= inset;
            card.text(&value, (x, y), 11., Align::Right, hex("ffffffd0"));
            x -= card.width(&value, 11.) + gap - 2.;
        }
    }

    fn roll_colors(&self, rank: usize) -> (Color, Color) {
        let (text, background) = ROLL_COLORS[rank];
        let text = hex(text);
        let background = hex(background);
        match self.theme.accent() {
            Some(accent) => {
                let ratio = ROLL_ACCENT[rank];
                let [r, g, b] = [accent.red(), accent.green(), accent.blue()]
                    .map(|channel| ((1. + (channel - 1.) * ratio) * 255.).round() as u8);
                (
                    Color::from_rgba8(r, g, b, (text.alpha() * 255.).round() as u8),
                    Color::from_rgba8(r, g, b, (background.alpha() * 255.).round() as u8),
                )
            }
            None => (text, background),
        }
    }
}

struct Card<'a> {
    canvas: Pixmap,
    assets: &'a Assets,
}

impl Card<'_> {
    fn template(&mut self, path: &str) {
        let image = self.assets.image(&Asset::ui(path));
        paint::sprite(
            &mut self.canvas,
            image,
            rect(0., 0., image.width() as f32, image.height() as f32),
        );
    }

    fn sprite(&mut self, asset: &Asset, at: tiny_skia::Rect) {
        paint::sprite(&mut self.canvas, self.assets.image(asset), at);
    }

    fn prop_icon(&mut self, prop: &str, at: tiny_skia::Rect) {
        if let Some(icon) = Asset::prop(prop) {
            self.sprite(&icon, at);
        }
    }

    fn panel(&mut self, area: tiny_skia::Rect) {
        paint::rounded_box(&mut self.canvas, area, 3., hex("00000088"));
    }

    fn width(&self, text: &str, size: f32) -> f32 {
        self.assets.font.width(text, size)
    }

    fn text(&mut self, text: &str, at: (f32, f32), size: f32, align: Align, color: Color) {
        self.assets
            .font
            .draw(&mut self.canvas, text, at, size, align, color);
    }

    fn left(&mut self, text: &str, x: f32, y: f32, size: f32) {
        self.text(text, (x, y), size, Align::Left, WHITE);
    }

    fn right(&mut self, text: &str, x: f32, y: f32, size: f32) {
        self.text(text, (x, y), size, Align::Right, WHITE);
    }
}
