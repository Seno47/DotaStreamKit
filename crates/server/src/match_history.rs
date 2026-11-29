//! Check ambiguous early finishes against the public match record. Only a match ID leaves the host.
use crate::{App, Model, match_result, now};
use dota_game_core::{automation, prediction, stats};
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

const GRACE_SECONDS: i64 = 15 * 60;

pub fn id(g: &Value) -> Option<u64> {
    let raw = automation::match_id(g);
    raw.as_u64()
        .or_else(|| raw.as_str()?.parse().ok())
        .filter(|v| *v > 0)
}

pub fn enqueue(m: &mut Model) {
    let g = &m.state["gsi"];
    if !match_result::short(g) || match_result::unscored(g) || g["heroDemoMode"] == true {
        return;
    }
    let Some(number) = id(g) else { return };
    let key = number.to_string();
    let stats_enabled = m.config["protection"]["matchIntel"]["showStreamerStats"] == true
        && g["playerTeam"].is_string();
    if (!stats_enabled && !crate::twitch_auth::ongoing(m))
        || match_result::recorded(&m.state["recentMatchResults"], &json!(key)).is_some()
    {
        return;
    }
    let first = !m.state["pendingMatchHistory"][&key].is_object();
    let mut snapshot = g.clone();
    if let Some(obj) = snapshot.as_object_mut() {
        obj.remove("activityDebug");
        obj.remove("lifecycleSeed");
    }
    if first {
        m.state["pendingMatchHistory"][&key] = json!({"snapshot": snapshot,
            "account":m.state["streamerStats"]["streamerAccountId"], "countStats":stats_enabled,
            "session":m.state["streamerStats"]["sessionStartedAt"], "online":m.state["twitch"]["isLive"] != false});
        m.event(
            "dota",
            format!("Checking match history for short game {key}"),
        );
    } else {
        // A repeated final packet can fill missing counters; never erase observed values.
        let stored = &mut m.state["pendingMatchHistory"][&key]["snapshot"];
        if let Some(fields) = snapshot.as_object() {
            for (k, v) in fields.iter().filter(|(_, v)| !v.is_null()) {
                if stored[k].is_null() {
                    stored[k] = v.clone();
                }
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Lookup {
    Scored { winner: &'static str, duration: u64 },
    Unscored,
    Missing,
    Unavailable,
}

async fn lookup(client: &Client, root: &str, number: u64) -> Lookup {
    let Ok(mut response) = client.get(format!("{root}/matches/{number}")).send().await else {
        return Lookup::Unavailable;
    };
    if response.status() == StatusCode::NOT_FOUND {
        return Lookup::Missing;
    }
    if !response.status().is_success() {
        return Lookup::Unavailable;
    }
    let mut bytes = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) if bytes.len() + chunk.len() <= 8 * 1024 * 1024 => {
                bytes.extend_from_slice(&chunk)
            }
            Ok(None) => break,
            _ => return Lookup::Unavailable,
        }
    }
    let Ok(doc) = serde_json::from_slice::<Value>(&bytes) else {
        return Lookup::Unavailable;
    };
    if doc["match_id"]
        .as_u64()
        .or_else(|| doc["match_id"].as_str()?.parse().ok())
        != Some(number)
    {
        return Lookup::Unavailable;
    }
    if match_result::reported_unscored(&doc) || doc["is_scored"] == false {
        return Lookup::Unscored;
    }
    match (
        doc["radiant_win"].as_bool(),
        doc["duration"].as_u64(),
        doc["start_time"].as_u64(),
    ) {
        (Some(radiant), Some(duration @ 1..), Some(1..)) => Lookup::Scored {
            winner: if radiant { "radiant" } else { "dire" },
            duration,
        },
        _ => Lookup::Unavailable,
    }
}

fn apply(m: &mut Model, key: &str, lookup: Lookup, at: i64) {
    if !m.state["pendingMatchHistory"][key].is_object() {
        return;
    }
    let invalid =
        match_result::recorded(&m.state["recentMatchResults"], &json!(key)) == Some("unscored");
    let job = &mut m.state["pendingMatchHistory"][key];
    let lookup = if invalid { Lookup::Unscored } else { lookup };
    match lookup {
        Lookup::Unavailable => {
            job["next"] = json!(at + 60);
            return;
        }
        Lookup::Missing => {
            let first = job["firstMissing"].as_i64().unwrap_or(at);
            let count = job["misses"].as_u64().unwrap_or(0) + 1;
            job["firstMissing"] = json!(first);
            job["misses"] = json!(count);
            if at - first < GRACE_SECONDS || count < 3 {
                job["next"] = json!(at + 30);
                return;
            }
        }
        _ => (),
    }
    let Some(job) = m.state["pendingMatchHistory"]
        .as_object_mut()
        .and_then(|q| q.remove(key))
    else {
        return;
    };
    let mut g = job["snapshot"].clone();
    let mut result = "";
    let scored = if let Lookup::Scored { winner, duration } = lookup {
        g["winTeam"] = json!(winner);
        g["clockTime"] = json!(duration);
        if let Some(team @ ("radiant" | "dire")) = g["playerTeam"].as_str() {
            result = if winner == team { "win" } else { "lose" };
        }
        if job["countStats"] == true
            && job["account"] == m.state["streamerStats"]["streamerAccountId"]
        {
            let cfg = &mut m.config["protection"]["matchIntel"];
            let state = &mut m.state["streamerStats"];
            let session = job["online"] == true && job["session"] == state["sessionStartedAt"];
            let applied = stats::apply(state, cfg, result, &json!(key), &now(), session);
            *state = applied["state"].clone();
            if applied["configChanged"] == true {
                *cfg = applied["config"].clone();
            }
        }
        true
    } else {
        false
    };
    match_result::remember(
        &mut m.state["recentMatchResults"],
        &json!(key),
        if scored { "counted" } else { "unscored" },
    );
    if m.state["activePredictionMeta"]["historyMatchId"] == key {
        let meta = &mut m.state["activePredictionMeta"];
        if scored && meta["unscoredMatch"] != true {
            meta["historyStatus"] = json!("confirmed");
            if !matches!(meta["latchedResult"].as_str(), Some("yes" | "no"))
                || matches!(
                    meta["type"].as_str(),
                    None | Some("win_loss" | "manual" | "radiant_win" | "dire_win")
                )
            {
                meta["latchedResult"] = json!(prediction::result(meta, &g, result));
            }
        } else {
            meta["unscoredMatch"] = json!(true);
            meta["historyStatus"] = json!("unscored");
        }
        let previous = m.state["gsi"].clone();
        crate::prediction_worker::observe(m, &previous);
    }
    m.event(
        "dota",
        if scored {
            format!("Match history confirmed game {key}")
        } else {
            format!("Short game {key} unscored or absent from match history after retries")
        },
    );
}

pub(super) async fn check(app: &App, client: &Client, root: &str, number: u64, at: i64) {
    let outcome = lookup(client, root, number).await;
    if let Err(error) = app
        .change(|m| {
            apply(m, &number.to_string(), outcome, at);
            Ok(())
        })
        .await
    {
        eprintln!("Match history update: {error}");
    }
    app.prediction_work.notify_one();
}

pub async fn run(app: App) {
    let Ok(client) = Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(concat!("DotaStreamKit/", env!("CARGO_PKG_VERSION")))
        .build()
    else {
        return;
    };
    loop {
        let at = chrono::Utc::now().timestamp();
        let selected = app.model.lock().await.state["pendingMatchHistory"]
            .as_object()
            .and_then(|q| {
                q.iter()
                    .filter(|(_, job)| job["next"].as_i64().unwrap_or(0) <= at)
                    .filter_map(|(key, _)| key.parse::<u64>().ok())
                    .next()
            });
        if let Some(number) = selected {
            check(&app, &client, "https://api.opendota.com/api", number, at).await;
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, routing::get};

    #[test]
    fn missing_history_survives_restart_and_outages_never_confirm_absence() {
        let dir = tempfile::tempdir().unwrap();
        let mut model = Model::load(dir.path(), 37273, false).unwrap();
        model.config["protection"]["matchIntel"]["showStreamerStats"] = json!(true);
        model.ingest(&json!({"map":{"matchid":"77","game_state":"POST_GAME","clock_time":50,"win_team":"radiant"},
            "player":{"activity":"playing","team_name":"radiant","accountid":42}}));
        apply(&mut model, "77", Lookup::Missing, 0);
        apply(&mut model, "77", Lookup::Missing, 40);
        crate::store::save(&dir.path().join("state.json"), &model.state).unwrap();
        let mut model = Model::load(dir.path(), 37273, false).unwrap();
        apply(&mut model, "77", Lookup::Unavailable, GRACE_SECONDS + 30);
        assert!(model.state["pendingMatchHistory"]["77"].is_object());
        apply(&mut model, "77", Lookup::Missing, GRACE_SECONDS + 100);
        assert!(!model.state["pendingMatchHistory"]["77"].is_object());
        assert_eq!(
            match_result::recorded(&model.state["recentMatchResults"], &json!(77)),
            Some("unscored")
        );
        assert_eq!(model.state["streamerStats"]["wins"], 0);
    }

    #[tokio::test]
    async fn verifies_exact_ids_and_distinguishes_missing_incomplete_and_unscored_records() {
        let router = Router::new()
            .route(
                "/matches/2",
                get(|| async { StatusCode::TOO_MANY_REQUESTS }),
            )
            .route(
                "/matches/3",
                get(|| async {
                    Json(json!({"match_id":4,"duration":180,"start_time":10,"radiant_win":true}))
                }),
            )
            .route(
                "/matches/4",
                get(|| async { Json(json!({"match_id":4,"duration":180,"radiant_win":true})) }),
            )
            .route(
                "/matches/5",
                get(|| async { Json(json!({"match_id":5,"match_outcome":65,"radiant_win":true})) }),
            )
            .route(
                "/matches/6",
                get(|| async {
                    Json(json!({"match_id":"6","duration":180,"start_time":10,"radiant_win":false}))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let client = Client::new();
        for (id, expected) in [
            (1, Lookup::Missing),
            (2, Lookup::Unavailable),
            (3, Lookup::Unavailable),
            (4, Lookup::Unavailable),
            (5, Lookup::Unscored),
            (
                6,
                Lookup::Scored {
                    winner: "dire",
                    duration: 180,
                },
            ),
        ] {
            assert_eq!(lookup(&client, &root, id).await, expected);
        }
        server.abort();
    }
}
