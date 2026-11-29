//! Match ownership and postponement rules for automated Twitch predictions.
use crate::{
    json::{display, number, text, truthy},
    prediction,
};
use serde_json::{Value, json};
pub fn profile(g: &Value) -> &'static str {
    if text(&g["playerActivity"]).eq_ignore_ascii_case("spectating") {
        "spectator"
    } else {
        "own"
    }
}
pub fn owner(meta: &Value) -> &'static str {
    if meta["profile"] == "spectator" {
        "spectator"
    } else {
        "own"
    }
}
pub fn match_id(g: &Value) -> Value {
    ["activeMatchId", "matchId"]
        .iter()
        .filter_map(|k| g.get(k))
        .find(|v| truthy(v))
        .cloned()
        .unwrap_or_default()
}
pub fn fallback(g: &Value, profile: &str) -> String {
    let (kind, key) = if profile == "spectator" {
        ("cycle", "spectatorCycle")
    } else {
        ("draft", "draftCycle")
    };
    format!("{profile}:{kind}:{}", number(&g[key]).unwrap_or(0.) as i64)
}
pub fn context(g: &Value, profile: &str) -> String {
    let id = match_id(g);
    if truthy(&id) {
        format!("{profile}:match:{}", display(&id))
    } else {
        fallback(g, profile)
    }
}
pub fn compatible_key(key: &str, g: &Value, profile: &str) -> bool {
    key == context(g, profile) || (truthy(&match_id(g)) && key == fallback(g, profile))
}
pub fn matches(meta: &Value, id: &Value, g: &Value) -> bool {
    let profile = owner(meta);
    if !meta.is_null() && !prediction::compatible(profile, text(&g["playerActivity"])) {
        return false;
    }
    if let Some(key) = meta["contextKey"].as_str().filter(|s| !s.is_empty()) {
        return key == context(g, profile);
    }
    let current = match_id(g);
    !truthy(id) || !truthy(&current) || display(id) == display(&current)
}
pub fn eligible(g: &Value, owner: &str) -> bool {
    if g["heroDemoMode"] == true {
        return false;
    }
    let game = text(&g["gameState"]).to_ascii_uppercase();
    if owner == "spectator" {
        return profile(g) == "spectator"
            && g["leftGameView"] != true
            && (game.contains("PRE_GAME") || game.contains("GAME_IN_PROGRESS"))
            && (truthy(&match_id(g)) || crate::json::metric(&g["clockTime"]).is_some());
    }
    g["playerHeroPicked"] == true
        && g["ownPickPhaseEnded"] == true
        && [
            "HERO_SELECTION",
            "STRATEGY_TIME",
            "TEAM_SHOWCASE",
            "PRE_GAME",
            "GAME_IN_PROGRESS",
        ]
        .iter()
        .any(|p| game.contains(p))
}
pub fn cancel(meta: &Value, id: &Value, cfg: &Value, previous: &Value, g: &Value) -> Value {
    let p = owner(meta);
    let key = context(g, p);
    let current = match_id(g);
    let bound = if truthy(id) { id } else { &current };
    let reason = if !meta.is_null() && !prediction::compatible(p, text(&g["playerActivity"])) {
        Some(format!(
            "prediction profile changed before it was closed ({p} -> {})",
            profile(g)
        ))
    } else if let Some(old) = meta["contextKey"]
        .as_str()
        .filter(|s| !s.is_empty() && *s != key)
    {
        Some(format!(
            "new game context started before prediction was closed ({old} -> {key})"
        ))
    } else if truthy(id) && truthy(&current) && id != &current {
        Some(format!(
            "new match started before prediction was closed ({} -> {})",
            display(id),
            display(&current)
        ))
    } else {
        None
    };
    if let Some(reason) = reason {
        return json!({"reason":reason,"delaySeconds":0,"protectContested":true,"matchId":id});
    }
    if prediction::left_active(previous, g) {
        return json!({"kind":"left_game_view","reason":"streamer left the active game view before prediction was resolved","delaySeconds":15,"matchId":bound});
    }
    let game = text(&g["gameState"]).to_ascii_uppercase();
    if game.contains("DISCONNECT") {
        return json!({"reason":"Dota reported disconnect during an active match","delaySeconds":cfg["autoCancelDisconnectSeconds"],"protectContested":true,"matchId":bound});
    }
    if game.contains("POST_GAME")
        && !truthy(&g["winTeam"])
        && [previous, g]
            .iter()
            .all(|v| number(&v["clockTime"]).unwrap_or(0.) < 300.)
    {
        return json!({"reason":"post-game reached without a winner for a short/unscored match","delaySeconds":60,"matchId":bound});
    }
    Value::Null
}
pub fn bind(state: &mut Value, g: &Value) {
    let id = match_id(g);
    if !truthy(&id) {
        return;
    }
    let p = profile(g);
    let cycle = fallback(g, p);
    let key = context(g, p);
    for field in ["autoPredictionCreatedKey", "autoPredictionSuppressedKey"] {
        if state[field] == cycle {
            state[field] = json!(key);
        }
    }
    if state["lastAutoPredictionAttempt"]["key"] == cycle {
        state["lastAutoPredictionAttempt"]["key"] = json!(key);
        state["lastAutoPredictionAttempt"]["matchId"] = id.clone();
    }
    if state["activePrediction"].is_null() || truthy(&state["activePredictionMatchId"]) {
        return;
    }
    let meta = &state["activePredictionMeta"];
    let p = owner(meta);
    let current = text(&meta["contextKey"]);
    if !prediction::compatible(p, text(&g["playerActivity"]))
        || (!current.is_empty() && !compatible_key(current, g, p))
    {
        return;
    }
    if current == fallback(g, p) {
        state["activePredictionMeta"]["contextKey"] = json!(context(g, p));
    }
    state["activePredictionMatchId"] = id.clone();
    if state["activePredictionRecovery"].is_object() {
        state["activePredictionRecovery"]["matchId"] = id;
        state["activePredictionRecovery"]["meta"] = state["activePredictionMeta"].clone();
    }
}
