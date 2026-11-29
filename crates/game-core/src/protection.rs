//! OBS mask visibility and queue debounce, shared by the HTTP service and replay tests.
use crate::{
    activity,
    json::{number, text, truthy},
};
use serde_json::{Value, json};

fn desired(
    mode: &Value,
    gsi: &Value,
    process: &Value,
    previous: &Value,
    now: f64,
    seen: f64,
) -> bool {
    let state = text(&gsi["gameState"]).to_ascii_uppercase();
    if process == false || activity::in_game(&state) || state.contains("POST_GAME") {
        return false;
    }
    if truthy(&gsi["queueSearchSignal"]) {
        return true;
    }
    if mode == "search" {
        return false;
    }
    if process == true && !truthy(&gsi["lastSeenAt"]) {
        return true;
    }
    if !seen.is_finite() || now - seen > 600_000.0 {
        return false;
    }
    if truthy(&gsi["leftGameView"]) {
        return true;
    }
    if truthy(&gsi["connected"]) {
        return !truthy(&gsi["inGameScreen"]);
    }
    truthy(&previous["active"]) || truthy(&previous["desired"])
}

/// Computes the four masks and returns queue state to retain for the next tick. Times are milliseconds.
pub fn update(
    settings: &Value,
    gsi: &Value,
    process: &Value,
    previous: &Value,
    now: f64,
    seen: f64,
) -> Value {
    let enabled = truthy(&settings["autoQueue"]) && process != false;
    let want = enabled
        && desired(
            &settings["queueAutoMode"],
            gsi,
            process,
            previous,
            now,
            seen,
        );
    let since = if !enabled || previous["desired"] != want {
        now
    } else {
        number(&previous["desiredSince"]).unwrap_or(now)
    };
    let delay = if want { 0.0 } else { 2500.0 };
    let active = enabled
        && if now - since >= delay {
            want
        } else {
            truthy(&previous["active"])
        };
    let connected = truthy(&gsi["connected"]);
    let own = !text(&gsi["playerActivity"]).eq_ignore_ascii_case("spectating");
    let state = text(&gsi["gameState"]).to_ascii_uppercase();
    let draft = connected && state.contains("HERO_SELECTION") && truthy(&settings["autoDraft"]);
    let end = truthy(&gsi["ownPickPhaseEnded"]);
    let game = connected && !truthy(&gsi["leftGameView"]) && activity::live(&state);
    json!({"queueAuto":{"active":active,"desired":want,"desiredSince":since},
        "protection":{"draft":own && (truthy(&settings["manualDraft"]) || (draft && !end)),
        "topBar":own && (truthy(&settings["manualTopBar"]) || (draft && end)),
        "minimap":own && (truthy(&settings["manualMinimap"]) || (truthy(&settings["autoMinimap"]) && game)),
        "queue":truthy(&settings["manualQueue"]) || active}})
}
