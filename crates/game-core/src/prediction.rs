//! Prediction settlement on incomplete and out-of-order GSI observations.
use crate::json::{contains_one, metric, number, text, truthy};
use serde_json::{Value, json};

fn yes_no(result: bool) -> &'static str {
    if result { "yes" } else { "no" }
}

fn threshold(observed: f64, target: f64, final_tick: bool) -> Option<&'static str> {
    if observed >= target {
        Some("yes")
    } else {
        final_tick.then_some("no")
    }
}

fn by_deadline(
    observed: f64,
    target: f64,
    clock: f64,
    deadline: f64,
    final_tick: bool,
    time_metric: bool,
) -> Option<&'static str> {
    if clock < deadline {
        return threshold(observed, target, final_tick);
    }
    if time_metric {
        return Some(yes_no(deadline / 60.0 >= target));
    }
    if clock == deadline {
        return Some(yes_no(observed >= target));
    }
    (observed < target).then_some("no")
}

fn observation(metric_name: &str, gsi: &Value) -> Option<f64> {
    if metric_name == "clock_minutes" {
        return Some(metric(&gsi["clockTime"])? / 60.0);
    }
    let field = match metric_name {
        "last_hits" => "lastHits",
        "kills" | "deaths" | "assists" | "denies" | "level" => metric_name,
        other => {
            let (team, stat) = other.split_once('_')?;
            if !matches!(team, "enemy" | "team" | "radiant" | "dire" | "total") {
                return None;
            }
            let suffix = match stat {
                "kills" => "Kills",
                "assists" => "Assists",
                "deaths" => "Deaths",
                _ => return None,
            };
            return metric(&gsi[format!("{team}{suffix}")]);
        }
    };
    metric(&gsi[field])
}

/// Evaluates the first provable outcome. Late packets cannot prove when a counter crossed a deadline.
///
/// ```
/// use dota_game_core::prediction::result;
/// use serde_json::json;
/// let meta = json!({"type":"last_hits_by_minute","target":50,"deadlineSeconds":600});
/// assert_eq!(result(&meta, &json!({"clockTime":601,"lastHits":50}), ""), None);
/// ```
pub fn result(meta: &Value, gsi: &Value, match_result: &str) -> Option<&'static str> {
    let kind = text(&meta["type"]);
    let ended = text(&gsi["gameState"])
        .to_ascii_uppercase()
        .contains("POST_GAME");
    let clock = metric(&gsi["clockTime"]);
    let deadline = metric(&meta["deadlineSeconds"]);
    let target = metric(&meta["target"]);
    match kind {
        "" | "win_loss" | "manual" => match match_result {
            "win" => Some("yes"),
            "lose" => Some("no"),
            _ => None,
        },
        "dire_win" | "radiant_win" => (ended && truthy(&gsi["winTeam"]))
            .then(|| yes_no(Some(text(&gsi["winTeam"])) == kind.strip_suffix("_win"))),
        "game_duration_at_least" => threshold(clock?, deadline?, ended),
        "streamer_kills" | "streamer_deaths" | "streamer_assists" => threshold(
            observation(kind.strip_prefix("streamer_")?, gsi)?,
            target?,
            ended,
        ),
        "last_hits_by_minute"
        | "total_kills_by_minute"
        | "radiant_kills_by_minute"
        | "dire_kills_by_minute" => by_deadline(
            observation(kind.strip_suffix("_by_minute")?, gsi)?,
            target?,
            clock?,
            deadline?,
            ended,
            false,
        ),
        "no_death_until" => {
            let (clock, deadline, deaths) = (clock?, deadline?, metric(&gsi["deaths"])?);
            if clock > deadline {
                return (deaths == 0.0).then_some("yes");
            }
            if deaths > 0.0 {
                Some("no")
            } else {
                threshold(clock, deadline, ended)
            }
        }
        "custom_condition" => {
            let name = text(&meta["metric"]);
            match text(&meta["condition"]) {
                "game_duration_at_least" => threshold(clock?, deadline?, ended),
                "metric_reaches_target" => threshold(observation(name, gsi)?, target?, ended),
                "metric_by_minute" => by_deadline(
                    observation(name, gsi)?,
                    target?,
                    clock?,
                    deadline?,
                    ended,
                    name == "clock_minutes",
                ),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Returns the points for all outcomes only when the Helix response is complete.
pub fn points(prediction: &Value) -> Option<Vec<f64>> {
    let outcomes = prediction["outcomes"].as_array()?;
    if outcomes.len() < 2 {
        return None;
    }
    outcomes
        .iter()
        .map(|outcome| number(&outcome["channelPoints"]).filter(|p| *p >= 0.0))
        .collect()
}

/// Whether the active automatic prediction can close entries at this game-clock tick.
pub fn should_lock(prediction: &Value, meta: &Value, settings: &Value, gsi: &Value) -> bool {
    let Some(cutoff) = metric(&settings["autoLockAtGameSeconds"]).filter(|v| *v > 0.0) else {
        return false;
    };
    prediction["status"] == "ACTIVE"
        && meta["creationMode"] != "manual"
        && number(&meta["createdAtGameSeconds"]).is_none_or(|n| n < cutoff)
        && metric(&gsi["clockTime"]).is_some_and(|n| n >= cutoff)
}

fn left_view(gsi: &Value) -> bool {
    !contains_one(
        &text(&gsi["gameState"]).to_ascii_uppercase(),
        &["DISCONNECT", "POST_GAME"],
    ) && (truthy(&gsi["leftGameView"]) || !truthy(&gsi["inGameScreen"]))
}

/// Detects leaving a previously active view without confusing it with normal post-game.
pub fn left_active(previous: &Value, gsi: &Value) -> bool {
    left_view(gsi)
        && (truthy(&previous["inGameScreen"])
            || contains_one(
                &text(&previous["gameState"]).to_ascii_uppercase(),
                &[
                    "HERO_SELECTION",
                    "STRATEGY_TIME",
                    "TEAM_SHOWCASE",
                    "PRE_GAME",
                    "GAME_IN_PROGRESS",
                ],
            )
            || number(&previous["clockTime"]).is_some_and(|n| n >= 0.0))
}

/// Keeps an in-flight cancellation candidate only while the player remains outside the match.
pub fn continue_left(candidate: &Value, gsi: &Value) -> bool {
    left_view(gsi)
        && (candidate["kind"] == "left_game_view"
            || candidate["reason"]
                == "streamer left the active game view before prediction was resolved")
}

/// Determines whether the current view belongs to the selected settings profile.
pub fn compatible(profile: &str, activity: &str) -> bool {
    match activity.trim().to_ascii_lowercase().as_str() {
        "spectating" => profile == "spectator",
        "playing" => profile != "spectator",
        _ => true,
    }
}

/// Records whether a manual or automatic prediction started before its entry cutoff.
pub fn creation(meta: &Value, options: &Value) -> Value {
    let mut out = meta.as_object().cloned().unwrap_or_default();
    out.insert(
        "creationMode".into(),
        json!(if options["automatic"] == true {
            "automatic"
        } else {
            "manual"
        }),
    );
    out.insert(
        "createdAtGameSeconds".into(),
        json!(metric(&options["clockTime"])),
    );
    Value::Object(out)
}

/// Builds a Helix prediction request from the dashboard's two labels and entry window.
pub fn create_body(options: &Value) -> Value {
    json!({"broadcaster_id":options["broadcasterId"],"title":options["title"],
        "outcomes":[{"title":options["yesTitle"]},{"title":options["noTitle"]}],
        "prediction_window":options["windowSeconds"]})
}
