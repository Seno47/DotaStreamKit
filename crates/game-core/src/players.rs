//! Builds the ten-slot match roster from local and spectator payloads.
use crate::json::{contains_one, display, first, number, text, truthy};
use crate::roster::{preferred, roster};
use serde_json::{Value, json};

pub(crate) const ACCOUNT_FIELDS: &[&str] = &[
    "accountid",
    "account_id",
    "accountId",
    "steamid",
    "steam_id",
];
const TEAM_SLOT: &[&str] = &["team_slot", "teamSlot"];
const PLAYER_SLOT: &[&str] = &["player_slot", "playerSlot"];
pub(crate) fn value<'a>(v: &'a Value, keys: &[&str]) -> &'a Value {
    preferred(keys.iter().map(|k| &v[k]))
}
fn name(v: &Value, keys: &[&str], limit: usize) -> String {
    let v = value(v, keys);
    if v.is_null() {
        String::new()
    } else {
        display(v).chars().take(limit).collect()
    }
}

/// Accepts Dota account IDs and exact textual SteamID64s without lossy float conversion.
pub fn account(v: &Value) -> Option<u32> {
    if v.is_number() {
        let n = v.as_f64()?;
        return (n >= 1.0 && n <= f64::from(u32::MAX) && n.fract() == 0.0).then_some(n as u32);
    }
    let s = v.as_str()?.trim();
    if !(1..=20).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = s.parse::<u64>().ok()?;
    const OFFSET: u64 = 76561197960265728;
    u32::try_from(if n > OFFSET { n - OFFSET } else { n })
        .ok()
        .filter(|n| *n != 0)
}

pub(crate) fn account_of(v: &Value) -> Option<u32> {
    first(v, ACCOUNT_FIELDS).and_then(account)
}
fn roster_side(s: &Value) -> Option<&'static str> {
    let s = text(s).to_ascii_lowercase();
    if contains_one(&s, &["dire", "bad"]) {
        Some("dire")
    } else if contains_one(&s, &["radiant", "good"]) {
        Some("radiant")
    } else {
        None
    }
}

pub(crate) fn player_slot(raw: Option<&Value>, p: &Value) -> Option<u32> {
    let offset = if roster_side(value(p, &["team_name", "team"])) == Some("dire") {
        5
    } else {
        0
    };
    let raw = raw.and_then(number);
    match raw {
        Some(n) if (0.0..=4.0).contains(&n) => Some(n as u32 + offset),
        Some(n) if (128.0..=132.0).contains(&n) => Some(n as u32 - 123),
        Some(n) if (5.0..=9.0).contains(&n) => Some(n as u32),
        _ => first(p, TEAM_SLOT)
            .and_then(number)
            .filter(|n| (0.0..=4.0).contains(n))
            .map(|n| n as u32 + offset),
    }
}

pub(crate) fn hero_token(v: &Value) -> String {
    let s = if truthy(v) {
        display(v).to_ascii_lowercase()
    } else {
        String::new()
    };
    s.strip_prefix("npc_dota_hero_")
        .unwrap_or(&s)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

fn inventory_key(key: &str) -> bool {
    contains_one(key, &["item", "inventory", "backpack", "stash", "neutral"])
}
fn inspectable(v: &Value, depth: u8) -> bool {
    if depth > 4 {
        return false;
    }
    if let Some(a) = v.as_array() {
        return a.iter().any(|v| inspectable(v, depth + 1));
    }
    v.as_object().is_some_and(|m| {
        m.iter().any(|(k, v)| {
            let k = k.to_ascii_lowercase();
            ["item", "inventory", "backpack", "stash", "neutral"]
                .iter()
                .any(|s| k.starts_with(s))
                || k.strip_prefix("slot")
                    .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
                || (inventory_key(&k) && inspectable(v, depth + 1))
        })
    })
}

fn aegis(s: &str) -> bool {
    s.split('_').any(|s| s.eq_ignore_ascii_case("aegis"))
}
fn has_aegis(v: &Value, depth: u8) -> bool {
    if depth > 4 {
        return false;
    }
    if let Some(s) = v.as_str() {
        return aegis(s);
    }
    if let Some(items) = v.as_array() {
        return items.iter().any(|v| has_aegis(v, depth + 1));
    }
    let Some(m) = v.as_object() else { return false };
    let item = text(value(v, &["name", "item_name", "itemName"])).to_ascii_lowercase();
    if item.starts_with("item_") || aegis(&item) {
        return aegis(&item);
    }
    if first(v, &["id", "item_id", "itemId"]).and_then(number) == Some(117.0) {
        return true;
    }
    m.iter().any(|(k, v)| {
        let container = inventory_key(&k.to_ascii_lowercase());
        if container && v.is_string() {
            return aegis(text(v));
        }
        (container || v.is_object() || v.is_array()) && has_aegis(v, depth + 1)
    })
}

pub(crate) fn legacy_n(v: Option<&Value>) -> Option<f64> {
    v.and_then(|v| if v.is_null() { Some(0.0) } else { number(v) })
}

fn player(p: &Value, hero: &Value, items: &Value, slot: u32, current: bool) -> Value {
    let alive = match &hero["alive"] {
        Value::Bool(b) => Some(*b),
        Value::String(s) if s == "true" || s == "false" => Some(s == "true"),
        _ => None,
    };
    let names = if current {
        &["name", "hero_name", "heroName", "localized_name"][..]
    } else {
        &["hero_name", "heroName", "hero"]
    };
    json!({"slot":slot,"team":if slot<5{"radiant"}else{"dire"},"source":if current{"current"}else{"roster"},
        "accountId":account_of(p),"name":name(p,&["name","player_name","personaname"],40),"hero":name(hero,names,60),
        "deaths":legacy_n(p.get("deaths")),"alive":alive,"respawnSeconds":first(hero,&["respawn_seconds","respawnSeconds"]).and_then(number),
        "hasItemData":inspectable(p,0)||inspectable(items,0),"hasAegis":has_aegis(p,0)||has_aegis(items,0)})
}
fn raw_slot(p: &Value) -> Option<u32> {
    player_slot(
        first(p, &["team_slot", "teamSlot", "player_slot", "playerSlot"]),
        p,
    )
}

fn current_slot(packet: &Value, sparse: bool) -> Option<u32> {
    let p = &packet["player"];
    let team = roster_side(value(p, &["team_name", "team"]));
    for keys in [TEAM_SLOT, PLAYER_SLOT] {
        if let Some(slot) = player_slot(first(p, keys), p) {
            return Some(slot);
        }
    }
    let target_id = account_of(p);
    let local_hero = value(
        &packet["hero"],
        &["name", "hero_name", "heroName", "localized_name"],
    );
    let target_hero = hero_token(preferred([
        local_hero,
        value(p, &["hero_name", "heroName", "hero"]),
    ]));
    let mut hero_match = None;
    for (_, r) in roster(packet) {
        let Some(s) = raw_slot(r) else { continue };
        let side = roster_side(value(r, &["team_name", "team"]));
        if team.is_some() && side.is_some() && team != side {
            continue;
        }
        if target_id.is_some() && target_id == account_of(r) {
            return Some(s);
        }
        if hero_match.is_none()
            && !target_hero.is_empty()
            && target_hero == hero_token(value(r, &["hero_name", "heroName", "hero", "hero_id"]))
        {
            hero_match = Some(s);
        }
    }
    hero_match.or_else(|| {
        if sparse {
            team.map(|s| if s == "dire" { 5 } else { 0 })
        } else {
            None
        }
    })
}

/// Returns the sorted roster and merges any richer current-player observations.
pub fn collect(packet: &Value) -> Vec<Value> {
    let mut players: Vec<_> = roster(packet)
        .filter_map(|(_, p)| Some(player(p, p, &Value::Null, raw_slot(p)?, false)))
        .collect();
    players.sort_by_key(|p| p["slot"].as_u64());
    let p = &packet["player"];
    let Some(slot) = p
        .as_object()
        .and_then(|_| current_slot(packet, players.len() <= 1))
    else {
        return players;
    };
    let current = player(p, &packet["hero"], &packet["items"], slot, true);
    if let Some(existing) = players.iter_mut().find(|p| {
        (truthy(&current["accountId"]) && p["accountId"] == current["accountId"])
            || p["slot"] == current["slot"]
    }) {
        for k in ["slot", "team"] {
            existing[k] = current[k].clone();
        }
        for k in ["accountId", "name", "hero"] {
            if !truthy(&existing[k]) {
                existing[k] = current[k].clone();
            }
        }
        for k in ["deaths", "alive", "respawnSeconds"] {
            if !current[k].is_null() {
                existing[k] = current[k].clone();
            }
        }
        existing["hasAegis"] = json!(
            current["hasAegis"] == true
                || (current["hasItemData"] != true && existing["hasAegis"] == true)
        );
        existing["hasItemData"] =
            json!(existing["hasItemData"] == true || current["hasItemData"] == true);
    } else {
        players.push(current);
        players.sort_by_key(|p| p["slot"].as_u64());
    }
    players
}

pub(crate) fn country(v: &Value) -> Value {
    let s = text(v).trim().to_ascii_uppercase();
    json!((s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase())).then_some(s))
}

/// Joins roster slots to cached OpenDota ranks and manual name/country overrides.
pub fn notable(players: &Value, ranks: &Value, custom: &Value) -> Vec<Value> {
    let mut overrides = std::collections::HashMap::new();
    for row in custom.as_array().into_iter().flatten() {
        if let Some(id) = first(row, &["accountId", "dotaId", "id"]).and_then(account) {
            overrides.insert(id,json!({"name":text(value(row,&["name","nickname"])).trim().chars().take(40).collect::<String>(),"countryCode":country(&row["countryCode"])}));
        }
    }
    let mut out = Vec::new();
    for p in players.as_array().into_iter().flatten() {
        let Some(id) = account(&p["accountId"]) else {
            continue;
        };
        let rank = &ranks[id.to_string()];
        let custom = overrides.get(&id).unwrap_or(&Value::Null);
        if !truthy(&rank["leaderboardRank"]) && custom.is_null() {
            continue;
        }
        out.push(json!({"slot":p["slot"],"accountId":p["accountId"],"name":preferred([&custom["name"],&rank["name"],&p["name"]]).as_str().unwrap_or_default(),
        "leaderboardRank":preferred([&rank["leaderboardRank"]]),"rankTier":preferred([&rank["rankTier"]]),"countryCode":country(preferred([&custom["countryCode"],&rank["countryCode"]]))}));
    }
    out.sort_by_key(|p| p["slot"].as_u64());
    out
}
