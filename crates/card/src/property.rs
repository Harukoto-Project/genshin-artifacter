pub fn label(prop: &str) -> &str {
    match prop {
        "FIGHT_PROP_BASE_ATTACK" => "基礎攻撃力",
        "FIGHT_PROP_ATTACK" => "攻撃力",
        "FIGHT_PROP_ATTACK_PERCENT" => "攻撃力%",
        "FIGHT_PROP_BASE_HP" => "基礎HP",
        "FIGHT_PROP_HP" => "HP",
        "FIGHT_PROP_HP_PERCENT" => "HP%",
        "FIGHT_PROP_BASE_DEFENSE" => "基礎防御力",
        "FIGHT_PROP_DEFENSE" => "防御力",
        "FIGHT_PROP_DEFENSE_PERCENT" => "防御力%",
        "FIGHT_PROP_BASE_SPEED" => "移動速度",
        "FIGHT_PROP_SPEED_PERCENT" => "移動速度%",
        "FIGHT_PROP_CRITICAL" => "会心率",
        "FIGHT_PROP_CRITICAL_HURT" => "会心ダメージ",
        "FIGHT_PROP_ANTI_CRITICAL" => "会心耐性",
        "FIGHT_PROP_CHARGE_EFFICIENCY" => "チャージ効率",
        "FIGHT_PROP_ADD_HURT" => "ダメージ増加",
        "FIGHT_PROP_SUB_HURT" => "被ダメージ軽減",
        "FIGHT_PROP_HEAL_ADD" => "与える治療効果",
        "FIGHT_PROP_HEALED_ADD" => "受ける治療効果",
        "FIGHT_PROP_ELEMENT_MASTERY" => "元素熟知",
        "FIGHT_PROP_PHYSICAL_SUB_HURT" => "物理耐性",
        "FIGHT_PROP_PHYSICAL_ADD_HURT" => "物理ダメージ",
        "FIGHT_PROP_WIND_ADD_HURT" => "風元素ダメージ",
        "FIGHT_PROP_ROCK_ADD_HURT" => "岩元素ダメージ",
        "FIGHT_PROP_ELEC_ADD_HURT" => "雷元素ダメージ",
        "FIGHT_PROP_GRASS_ADD_HURT" => "草元素ダメージ",
        "FIGHT_PROP_WATER_ADD_HURT" => "水元素ダメージ",
        "FIGHT_PROP_FIRE_ADD_HURT" => "炎元素ダメージ",
        "FIGHT_PROP_ICE_ADD_HURT" => "氷元素ダメージ",
        "FIGHT_PROP_WIND_SUB_HURT" => "風元素耐性",
        "FIGHT_PROP_ROCK_SUB_HURT" => "岩元素耐性",
        "FIGHT_PROP_ELEC_SUB_HURT" => "雷元素耐性",
        "FIGHT_PROP_GRASS_SUB_HURT" => "草元素耐性",
        "FIGHT_PROP_WATER_SUB_HURT" => "水元素耐性",
        "FIGHT_PROP_FIRE_SUB_HURT" => "炎元素耐性",
        "FIGHT_PROP_ICE_SUB_HURT" => "氷元素耐性",
        "FIGHT_PROP_EFFECT_HIT" => "効果命中",
        "FIGHT_PROP_EFFECT_RESIST" => "効果抵抗",
        "FIGHT_PROP_FREEZE_SHORTEN" => "凍結時間短縮",
        "FIGHT_PROP_DIZZY_SHORTEN" => "スタン時間短縮",
        "FIGHT_PROP_SKILL_CD_MINUS_RATIO" => "クールタイム短縮",
        "FIGHT_PROP_SHIELD_COST_MINUS_RATIO" => "シールド強化",
        _ => prop,
    }
}

pub fn percent(prop: &str) -> bool {
    !matches!(
        prop,
        "FIGHT_PROP_BASE_ATTACK"
            | "FIGHT_PROP_ATTACK"
            | "FIGHT_PROP_BASE_HP"
            | "FIGHT_PROP_HP"
            | "FIGHT_PROP_BASE_DEFENSE"
            | "FIGHT_PROP_DEFENSE"
            | "FIGHT_PROP_BASE_SPEED"
            | "FIGHT_PROP_ELEMENT_MASTERY"
    )
}

pub fn damage(id: u32) -> &'static str {
    match id {
        30 => "FIGHT_PROP_PHYSICAL_ADD_HURT",
        40 => "FIGHT_PROP_FIRE_ADD_HURT",
        41 => "FIGHT_PROP_ELEC_ADD_HURT",
        42 => "FIGHT_PROP_WATER_ADD_HURT",
        43 => "FIGHT_PROP_GRASS_ADD_HURT",
        44 => "FIGHT_PROP_WIND_ADD_HURT",
        45 => "FIGHT_PROP_ROCK_ADD_HURT",
        46 => "FIGHT_PROP_ICE_ADD_HURT",
        _ => unreachable!(),
    }
}

pub fn affix_prop(id: u32) -> Option<&'static str> {
    match id {
        2 => Some("FIGHT_PROP_HP"),
        3 => Some("FIGHT_PROP_HP_PERCENT"),
        5 => Some("FIGHT_PROP_ATTACK"),
        6 => Some("FIGHT_PROP_ATTACK_PERCENT"),
        8 => Some("FIGHT_PROP_DEFENSE"),
        9 => Some("FIGHT_PROP_DEFENSE_PERCENT"),
        20 => Some("FIGHT_PROP_CRITICAL"),
        22 => Some("FIGHT_PROP_CRITICAL_HURT"),
        23 => Some("FIGHT_PROP_CHARGE_EFFICIENCY"),
        28 => Some("FIGHT_PROP_ELEMENT_MASTERY"),
        _ => None,
    }
}

pub fn display(prop: &str, value: f64) -> String {
    if percent(prop) {
        format!("{}%", rounded_tenth(value))
    } else {
        integer(value)
    }
}

pub fn rounded_tenth(value: f64) -> f64 {
    (value * 10. + 0.5).floor() / 10.
}

pub fn integer(value: f64) -> String {
    let digits = ((value.abs() + 0.5).floor() as u64).to_string();
    let mut formatted = String::new();
    if value.is_sign_negative() && digits != "0" {
        formatted.push('-');
    }
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(digit);
    }
    formatted
}
