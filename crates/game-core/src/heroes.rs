//! Dota hero display names, including Valve's legacy NPC aliases.
use crate::json::{display, number, truthy};
use serde_json::Value;

fn by_id(id: u32) -> Option<&'static str> {
    Some(match id {
        1 => "Anti-Mage",
        2 => "Axe",
        3 => "Bane",
        4 => "Bloodseeker",
        5 => "Crystal Maiden",
        6 => "Drow Ranger",
        7 => "Earthshaker",
        8 => "Juggernaut",
        9 => "Mirana",
        10 => "Morphling",
        11 => "Shadow Fiend",
        12 => "Phantom Lancer",
        13 => "Puck",
        14 => "Pudge",
        15 => "Razor",
        16 => "Sand King",
        17 => "Storm Spirit",
        18 => "Sven",
        19 => "Tiny",
        20 => "Vengeful Spirit",
        21 => "Windranger",
        22 => "Zeus",
        23 => "Kunkka",
        25 => "Lina",
        26 => "Lion",
        27 => "Shadow Shaman",
        28 => "Slardar",
        29 => "Tidehunter",
        30 => "Witch Doctor",
        31 => "Lich",
        32 => "Riki",
        33 => "Enigma",
        34 => "Tinker",
        35 => "Sniper",
        36 => "Necrophos",
        37 => "Warlock",
        38 => "Beastmaster",
        39 => "Queen of Pain",
        40 => "Venomancer",
        41 => "Faceless Void",
        42 => "Wraith King",
        43 => "Death Prophet",
        44 => "Phantom Assassin",
        45 => "Pugna",
        46 => "Templar Assassin",
        47 => "Viper",
        48 => "Luna",
        49 => "Dragon Knight",
        50 => "Dazzle",
        51 => "Clockwerk",
        52 => "Leshrac",
        53 => "Nature's Prophet",
        54 => "Lifestealer",
        55 => "Dark Seer",
        56 => "Clinkz",
        57 => "Omniknight",
        58 => "Enchantress",
        59 => "Huskar",
        60 => "Night Stalker",
        61 => "Broodmother",
        62 => "Bounty Hunter",
        63 => "Weaver",
        64 => "Jakiro",
        65 => "Batrider",
        66 => "Chen",
        67 => "Spectre",
        68 => "Ancient Apparition",
        69 => "Doom",
        70 => "Ursa",
        71 => "Spirit Breaker",
        72 => "Gyrocopter",
        73 => "Alchemist",
        74 => "Invoker",
        75 => "Silencer",
        76 => "Outworld Devourer",
        77 => "Lycan",
        78 => "Brewmaster",
        79 => "Shadow Demon",
        80 => "Lone Druid",
        81 => "Chaos Knight",
        82 => "Meepo",
        83 => "Treant Protector",
        84 => "Ogre Magi",
        85 => "Undying",
        86 => "Rubick",
        87 => "Disruptor",
        88 => "Nyx Assassin",
        89 => "Naga Siren",
        90 => "Keeper of the Light",
        91 => "Io",
        92 => "Visage",
        94 => "Medusa",
        95 => "Troll Warlord",
        96 => "Centaur Warrunner",
        97 => "Magnus",
        98 => "Timbersaw",
        99 => "Bristleback",
        100 => "Tusk",
        101 => "Skywrath Mage",
        102 => "Abaddon",
        103 => "Elder Titan",
        104 => "Legion Commander",
        105 => "Techies",
        106 => "Ember Spirit",
        107 => "Earth Spirit",
        108 => "Underlord",
        109 => "Terrorblade",
        110 => "Phoenix",
        111 => "Oracle",
        112 => "Winter Wyvern",
        113 => "Arc Warden",
        114 => "Monkey King",
        119 => "Dark Willow",
        120 => "Pangolier",
        121 => "Grimstroke",
        123 => "Hoodwink",
        126 => "Void Spirit",
        128 => "Snapfire",
        129 => "Mars",
        131 => "Ringmaster",
        135 => "Dawnbreaker",
        136 => "Marci",
        137 => "Primal Beast",
        138 => "Muerta",
        145 => "Kez",
        155 => "Largo",
        _ => return None,
    })
}

fn npc(name: &str) -> Option<&'static str> {
    Some(match name {
        "npc_dota_hero_antimage" => "Anti-Mage",
        "npc_dota_hero_nevermore" => "Shadow Fiend",
        "npc_dota_hero_furion" => "Nature's Prophet",
        "npc_dota_hero_life_stealer" => "Lifestealer",
        "npc_dota_hero_rattletrap" => "Clockwerk",
        "npc_dota_hero_skeleton_king" => "Wraith King",
        "npc_dota_hero_zuus" => "Zeus",
        "npc_dota_hero_necrolyte" => "Necrophos",
        "npc_dota_hero_obsidian_destroyer" => "Outworld Devourer",
        "npc_dota_hero_magnataur" => "Magnus",
        "npc_dota_hero_shredder" => "Timbersaw",
        "npc_dota_hero_wisp" => "Io",
        "npc_dota_hero_abyssal_underlord" => "Underlord",
        "npc_dota_hero_bird_samurai" => "Kez",
        "npc_dota_hero_ring_master" => "Ringmaster",
        _ => return None,
    })
}

/// Formats a numeric hero ID, NPC alias or free-form GSI hero name.
pub fn format(value: &Value) -> String {
    let raw = if truthy(value) {
        display(value)
    } else {
        String::new()
    };
    let raw = raw.trim();
    if let Some(name) = lookup(value).or_else(|| npc(raw)) {
        return name.into();
    }
    let raw = raw
        .strip_prefix("npc_dota_hero_")
        .unwrap_or(raw)
        .replace('_', " ");
    let raw = raw.trim();
    if raw.is_empty() {
        return "hero".into();
    }
    let mut boundary = true;
    raw.chars()
        .map(|c| {
            let word = c.is_ascii_alphanumeric() || c == '_';
            let out = if boundary { c.to_ascii_uppercase() } else { c };
            boundary = !word;
            out
        })
        .collect()
}

pub(crate) fn lookup(id: &Value) -> Option<&'static str> {
    let n = number(id)?;
    (n.fract() == 0.0 && n > 0.0 && n <= u32::MAX.into())
        .then(|| by_id(n as u32))
        .flatten()
}
