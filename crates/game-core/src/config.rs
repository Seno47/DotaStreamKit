//! Settings shared by the desktop host, browser and native HTTP API.
use crate::{
    json::{display, text, truthy},
    players, stream_settings,
};
use serde_json::{Value, json};

pub(crate) fn string(v: &Value) -> String {
    if truthy(v) { display(v) } else { String::new() }
}
pub(crate) fn cut(s: &str, limit: usize) -> String {
    String::from_utf16_lossy(&s.encode_utf16().take(limit).collect::<Vec<_>>())
}
pub(crate) fn label(v: &Value, fallback: &str, limit: usize) -> String {
    let s = string(v);
    cut(
        if s.trim().is_empty() || s.contains("??") {
            fallback
        } else {
            &s
        },
        limit,
    )
}
/// The historical inputs accept integer prefixes, including CSS-style numeric strings.
pub(crate) fn clamp(v: &Value, min: i64, max: i64) -> i64 {
    let input = display(v);
    let input = input.trim_start();
    let neg = input.starts_with('-');
    let digits = input.trim_start_matches(['-', '+']);
    if digits.len() + usize::from(neg || input.starts_with('+')) != input.len() {
        return min;
    }
    let n = digits
        .bytes()
        .take_while(u8::is_ascii_digit)
        .fold(None, |n: Option<i64>, b| {
            Some(
                n.unwrap_or(0)
                    .saturating_mul(10)
                    .saturating_add(i64::from(b - b'0')),
            )
        });
    n.map_or(min, |n| if neg { -n } else { n }).clamp(min, max)
}
fn choice(v: &mut Value, key: &str, allowed: &[&str]) {
    if !allowed.contains(&text(&v[key])) || !v[key].is_string() {
        v[key] = json!(allowed[0]);
    }
}
fn offset(v: &Value) -> Value {
    json!({"x":clamp(&v["x"],-1920,1920),"y":clamp(&v["y"],-1080,1080)})
}
fn intel(v: &mut Value, spectator: bool) {
    for k in ["enabled", "showPlayerRanks"] {
        v[k] = json!(v[k] != false);
    }
    v["showPlayerFlags"] = json!(v["showPlayerFlags"] == true);
    if spectator {
        v["showSpectatorGameLabel"] = json!(v["showSpectatorGameLabel"] != false);
        v["spectatorGameLabelTemplate"] = json!(label(
            &v["spectatorGameLabelTemplate"],
            "Spectating game: {game_id}",
            120
        ));
    } else if let Some(map) = v.as_object_mut() {
        map.remove("showSpectatorGameLabel");
        map.remove("spectatorGameLabelTemplate");
    }
    let legacy = v
        .as_object_mut()
        .and_then(|map| map.remove("showAegisRoshan"));
    for k in ["showAegisTimer", "showRoshanTimer"] {
        v[k] = json!(v[k] != false && legacy != Some(json!(false)));
    }
    choice(
        v,
        "rankDisplayMode",
        &["minutes", "full_game", "pre_game_only"],
    );
    v["rankDisplayMinutes"] = json!(clamp(&v["rankDisplayMinutes"], 1, 30));
    let source = v["overlayPositions"].take();
    let mut positions = json!({});
    let old = offset(&source["streamerMmrGoal"]);
    for key in [
        "streamerStatsMenu",
        "streamerStatsGame",
        "streamerMmrGoalMenu",
        "streamerMmrGoalGame",
        "streamerMmrGoal",
        "roshanTimer",
        "predictionOverlay",
    ] {
        let p = offset(&source[key]);
        positions[key] = if matches!(key, "streamerMmrGoalMenu" | "streamerMmrGoalGame")
            && v["streamerMmrGoalSplitPositionsMigrated"] != true
            && p == json!({"x":0,"y":0})
        {
            old.clone()
        } else {
            p
        };
    }
    v["overlayPositions"] = positions;
    v["streamerMmrGoalSplitPositionsMigrated"] = json!(true);
    let mut rows = Vec::<Value>::new();
    for row in v["customPlayers"].as_array().into_iter().flatten() {
        let Some(id) =
            crate::json::first(row, &["accountId", "dotaId", "id"]).and_then(players::account)
        else {
            continue;
        };
        let name = if truthy(&row["name"]) {
            &row["name"]
        } else {
            &row["nickname"]
        };
        let item = json!({"accountId":id,"name":cut(string(name).trim(),40),"countryCode":players::country(&row["countryCode"])});
        if let Some(old) = rows.iter_mut().find(|v| v["accountId"] == id) {
            *old = item
        } else {
            rows.push(item)
        }
    }
    rows.truncate(50);
    v["customPlayers"] = json!(rows);
    stream_settings::normalize(v);
}
pub fn section(name: &str, v: &mut Value, defaults: &Value, windows: bool, ms: u64) {
    if !v.is_object() {
        *v = json!({});
    }
    match name {
        "broadcast" => {
            for key in ["spoilerFree", "highlights", "twitchMarkers"] {
                v[key] = json!(v[key] == true);
            }
            v["delaySeconds"] = json!(v["delaySeconds"].as_u64().unwrap_or(120).clamp(1, 1800));
            v["markerDelaySeconds"] =
                json!(v["markerDelaySeconds"].as_u64().unwrap_or(0).min(1800));
        }
        "matchIntel" | "spectatorMatchIntel" => intel(v, name == "spectatorMatchIntel"),
        "predictions" | "spectatorPredictions" => {
            crate::prediction_settings::normalize(v, defaults, ms)
        }
        "protectionGeometry" => crate::legacy_geometry::migrate(v, defaults),
        "ui" => {
            choice(v, "language", &["auto", "ru", "en"]);
            choice(v, "predictionTemplateLanguage", &["", "ru", "en"]);
        }
        "deployment" => {
            choice(v, "mode", &["local", "server"]);
            let raw = string(&v["publicBaseUrl"]);
            let url = raw.trim().trim_end_matches('/');
            let lower = url.to_ascii_lowercase();
            v["publicBaseUrl"] = json!(if !url.is_empty()
                && !lower.starts_with("https://")
                && !lower.starts_with("http://")
            {
                format!("https://{url}")
            } else {
                url.into()
            });
        }
        "updates" => {
            if v["autoInstallDefaultVersion"] != 2 {
                v["autoInstall"] = json!(true);
                v["autoInstallDefaultVersion"] = json!(2);
            }
            v["autoCheck"] = json!(true);
            v["autoInstall"] = json!(windows && v["autoInstall"] != false);
        }
        "twitch" => {
            choice(v, "channelMode", &["personal", "separate"]);
            for key in ["targetChannelLogin", "targetBroadcasterLogin"] {
                let raw = string(&v[key]);
                let login = raw.trim();
                v[key] = json!(login.strip_prefix('@').unwrap_or(login).to_lowercase());
            }
            v["targetBroadcasterId"] = json!(string(&v["targetBroadcasterId"]).trim());
        }
        _ => {}
    }
}
