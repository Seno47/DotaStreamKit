//! Activity, reconnect seeds, and transitions between own and spectator matches.
use crate::{
    json::{contains_one, display, first, metric, number, text, truthy},
    roster::{preferred, side},
};
use serde_json::{Value, json};

pub(crate) fn live(state: &str) -> bool {
    contains_one(state, &["PRE_GAME", "GAME_IN_PROGRESS"])
}
pub(crate) fn in_game(state: &str) -> bool {
    live(state) || contains_one(state, &["HERO_SELECTION", "STRATEGY_TIME", "TEAM_SHOWCASE"])
}

pub(crate) fn local_payload(packet: &Value) -> bool {
    let p = &packet["player"];
    let h = &packet["hero"];
    [
        "team",
        "team_name",
        "accountid",
        "account_id",
        "accountId",
        "steamid",
        "steam_id",
    ]
    .iter()
    .any(|k| truthy(&p[k]))
        || [
            "player_slot",
            "playerSlot",
            "team_slot",
            "teamSlot",
            "kills",
            "deaths",
            "assists",
            "last_hits",
            "lastHits",
            "denies",
        ]
        .iter()
        .any(|k| p.get(k).is_some())
        || ["id", "hero_id", "level"]
            .iter()
            .any(|k| h.get(k).is_some())
        || truthy(&h["name"])
        || truthy(&h["localized_name"])
}

fn normalize(s: &str) -> Option<String> {
    let s = s.trim().to_ascii_lowercase();
    if contains_one(&s, &["spectat", "watch"]) {
        return Some("spectating".into());
    }
    if contains_one(&s, &["play", "ingame", "in_game", "in-game"]) {
        return Some("playing".into());
    }
    let clean: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "_ -".contains(*c))
        .take(40)
        .collect();
    (!clean.is_empty()).then_some(clean)
}

pub(crate) fn signal(packet: &Value) -> (Vec<Value>, Value) {
    let mut candidates = Vec::new();
    for (group, keys) in [
        ("player", &["activity", "status", "state"][..]),
        (
            "provider",
            &["activity", "status", "player_activity", "playerActivity"],
        ),
        (
            "map",
            &["activity", "status", "player_activity", "playerActivity"],
        ),
    ] {
        for key in keys {
            if let Some(v) = packet[group].get(key).filter(|v| !v.is_null()) {
                let s = display(v);
                if !s.trim().is_empty() {
                    candidates.push(json!({"source":format!("{group}.{key}"),"value":s.trim()}));
                }
            }
        }
    }
    let chosen = candidates
        .iter()
        .find_map(|v| {
            normalize(text(&v["value"])).map(
                |activity| json!({"source":v["source"],"value":v["value"],"normalized":activity}),
            )
        })
        .unwrap_or_else(|| json!({"source":"fallback","value":"","normalized":null}));
    (candidates, chosen)
}

pub(crate) fn previous_state(previous: &Value) -> Value {
    let seed = &previous["lifecycleSeed"];
    let mut p = previous.clone();
    if !p.is_object() {
        p = json!({});
    }
    p["connected"] = json!(previous["connected"] == true || truthy(&seed["lastSeenAt"]));
    for k in ["gameState", "playerActivity", "matchId", "activeMatchId"] {
        p[k] = preferred([&previous[k], &seed[k]]).clone();
    }
    p["clockTime"] = json!(metric(&previous["clockTime"]).or_else(|| metric(&seed["clockTime"])));
    p
}

pub(crate) fn match_id(p: &Value) -> &Value {
    preferred([&p["activeMatchId"], &p["matchId"]])
}
pub(crate) fn same_id(a: &Value, b: &Value) -> bool {
    truthy(a) && truthy(b) && display(a) == display(b)
}

pub(crate) fn inferred(
    previous: &Value,
    signal: &Value,
    state: &str,
    id: &Value,
    local: bool,
    streamer: bool,
) -> Value {
    if truthy(&signal["normalized"]) {
        return signal["normalized"].clone();
    }
    if !in_game(state) {
        return Value::Null;
    }
    if local
        || streamer
        || (same_id(id, match_id(previous))
            && truthy(&previous["connected"])
            && previous["playerActivity"] == "playing")
    {
        return json!("playing");
    }
    json!(live(state).then_some("spectating"))
}

pub(crate) struct Cycle {
    pub fresh: bool,
    pub draft: u64,
    pub spectator: u64,
    pub changed: bool,
}
pub(crate) fn cycle(
    previous: &Value,
    state: &str,
    id: &Value,
    clock: &Value,
    activity: &Value,
) -> Cycle {
    let old_state = text(&previous["gameState"]).to_ascii_uppercase();
    let old_id = match_id(previous);
    let changed = truthy(id) && truthy(old_id) && !same_id(id, old_id);
    let rewind = metric(clock)
        .zip(metric(&previous["clockTime"]))
        .is_some_and(|(a, b)| a + 30.0 < b);
    let fresh = (state.contains("HERO_SELECTION") && !old_state.contains("HERO_SELECTION"))
        || (activity == "playing"
            && in_game(state)
            && (changed
                || (previous["playerActivity"] == "playing"
                    && in_game(&old_state)
                    && rewind
                    && !same_id(id, old_id))));
    let new_spectator = activity == "spectating"
        && live(state)
        && (previous["playerActivity"] != "spectating" || !live(&old_state) || rewind || changed);
    Cycle {
        fresh,
        changed,
        draft: previous["draftCycle"].as_u64().unwrap_or_default() + u64::from(fresh),
        spectator: previous["spectatorCycle"].as_u64().unwrap_or_default()
            + u64::from(new_spectator),
    }
}

pub(crate) fn active_match(
    previous: &Value,
    id: &Value,
    state: &str,
    activity: &Value,
    cycle: &Cycle,
) -> Value {
    if state.contains("POST_GAME") {
        return Value::Null;
    }
    if truthy(id) {
        return id.clone();
    }
    let inherit = if activity == "spectating" {
        previous["playerActivity"] == "spectating"
            && previous["spectatorCycle"].as_u64().unwrap_or_default() == cycle.spectator
    } else {
        truthy(&previous["connected"])
    };
    if !cycle.fresh && inherit {
        match_id(previous).clone()
    } else {
        Value::Null
    }
}

pub(crate) fn player_team(p: &Value, streamer: &Value, previous: &Value) -> Option<&'static str> {
    side(preferred([
        &p["team_name"],
        &p["team"],
        &streamer["team"],
        &p["activity"],
    ]))
    .or_else(|| {
        let s = number(first(p, &["player_slot", "playerSlot"])?)?;
        if s >= 128.0 || (5.0..10.0).contains(&s) {
            Some("dire")
        } else {
            (0.0..5.0).contains(&s).then_some("radiant")
        }
    })
    .or_else(|| side(&previous["playerTeam"]))
    .or_else(|| {
        let s = number(first(p, &["team_slot", "teamSlot"])?)?;
        (0.0..10.0)
            .contains(&s)
            .then_some(if s < 5.0 { "radiant" } else { "dire" })
    })
}
