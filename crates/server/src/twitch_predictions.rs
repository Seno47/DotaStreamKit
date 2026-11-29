//! Twitch prediction ownership, manual creation, reconciliation and settlement.
use crate::{
    App, Model, now, response,
    twitch_auth::{Auth, helix, ongoing, s},
    twitch_http::{Failure, Result},
    twitch_routes::broadcaster,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use reqwest::Method;
use serde_json::{Value, json};

use dota_game_core::automation::{compatible_key, context, eligible, match_id, profile};
pub fn settings<'a>(m: &'a Model, profile: &str) -> &'a Value {
    &m.config[if profile == "spectator" {
        "spectatorPredictions"
    } else {
        "predictions"
    }]
}
fn active_state(v: &Value) -> bool {
    matches!(v["status"].as_str(), Some("ACTIVE" | "LOCKED"))
}
pub fn winning_outcome<'a>(active: &'a Value, result: &str) -> Option<&'a str> {
    active["outcomes"].as_array()?.iter().find(|o| {
        o["kind"] == result
            || (result == "yes" && o["kind"] == "win")
            || (result == "no" && o["kind"] == "lose")
    })?["id"]
        .as_str()
}
fn clear(m: &mut Model) {
    for key in [
        "activePrediction",
        "activePredictionMeta",
        "activePredictionMatchId",
        "predictionCancelCandidate",
        "activePredictionRecovery",
        "activePredictionSyncedAt",
    ] {
        m.state[key] = Value::Null;
    }
}
fn record(m: &mut Model, item: &Value, meta: &Value, match_id: &Value) {
    let yes = &meta["outcomes"]["yesTitle"];
    let no = &meta["outcomes"]["noTitle"];
    let profile = meta["profile"].as_str().unwrap_or("own");
    let outcomes=item["outcomes"].as_array().into_iter().flatten().map(|o|json!({"id":o["id"],"title":o["title"],"users":o["users"],"channelPoints":o["channel_points"],"color":o["color"],"kind":if &o["title"]==yes{Some("yes")}else if &o["title"]==no{Some("no")}else{None}})).collect::<Vec<_>>();
    let first = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| {
                meta.get(key)
                    .filter(|v| !v.is_null() && **v != "" && **v != 0)
            })
            .cloned()
            .unwrap_or_default()
    };
    let window = [
        &item["prediction_window"],
        &item["predictionWindow"],
        &meta["predictionWindowSeconds"],
        &meta["windowSeconds"],
        &settings(m, profile)["windowSeconds"],
    ]
    .into_iter()
    .find_map(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()))
    .unwrap_or(30)
    .clamp(30, 1800);
    let stamp = now();
    m.state["activePrediction"] = json!({"id":item["id"],"title":item["title"],"status":item["status"],"createdAt":item["created_at"],"lockedAt":item["locked_at"],"predictionWindowSeconds":window,"profile":profile,"type":first(&["typeLabel","typeId","type"]),"target":first(&["target"]),"minute":first(&["minute"]),"outcomes":outcomes});
    m.state["activePredictionRecovery"] = json!({"id":item["id"],"title":item["title"],"status":item["status"],"matchId":match_id,"createdAt":item["created_at"],"rememberedAt":stamp,"meta":meta});
    m.state["activePredictionMeta"] = meta.clone();
    m.state["activePredictionMatchId"] = match_id.clone();
    m.state["activePredictionSyncedAt"] = json!(stamp);
}
pub async fn sync(app: &App) -> Result<()> {
    let m = app.model.lock().await;
    let (id, meta, mid) = if ongoing(&m) {
        (
            s(&m.state["activePrediction"], "id").to_owned(),
            m.state["activePredictionMeta"].clone(),
            m.state["activePredictionMatchId"].clone(),
        )
    } else {
        let recovery = &m.state["activePredictionRecovery"];
        let id = s(recovery, "id");
        if id.is_empty() {
            return Ok(());
        }
        if recovery["rememberedAt"]
            .as_str()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .is_some_and(|t| chrono::Utc::now().timestamp() - t.timestamp() > 86400)
        {
            drop(m);
            return app
                .change(|m| {
                    clear(m);
                    Ok(())
                })
                .await;
        }
        (
            id.into(),
            recovery["meta"].clone(),
            recovery["matchId"].clone(),
        )
    };
    let channel = broadcaster(&m, true)?;
    if meta["broadcasterId"]
        .as_str()
        .is_some_and(|old| old != channel)
    {
        return Err(Failure::conflict(
            "Prediction belongs to another broadcaster",
        ));
    }
    drop(m);
    let result = helix(
        app,
        Method::GET,
        "predictions",
        &[("broadcaster_id", &channel), ("id", &id)],
        None,
    )
    .await?;
    let item = result["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["id"] == id);
    app.change(|m| {
        if let Some(p) = item.filter(|p| active_state(p)) {
            // GSI may bind the match or invalidate a latched outcome while Helix is in flight.
            let (meta, mid) = if m.state["activePrediction"]["id"] == id {
                (
                    m.state["activePredictionMeta"].clone(),
                    m.state["activePredictionMatchId"].clone(),
                )
            } else {
                (meta, mid)
            };
            record(m, p, &meta, &mid);
        } else {
            clear(m);
        }
        Ok(())
    })
    .await
}
pub async fn refresh(State(app): State<App>) -> Result<Response> {
    let _guard = app.auth.operation.lock().await;
    sync(&app).await?;
    Ok(response(app.model.lock().await.snapshot()))
}
pub async fn create(State(app): State<App>, Json(body): Json<Value>) -> Result<Response> {
    let _guard = app.auth.operation.try_lock().map_err(|_| Auth::busy())?;
    Ok(response(create_locked(&app, &body, None).await?))
}
pub async fn create_locked(
    app: &App,
    body: &Value,
    automatic: Option<(&str, &str)>,
) -> Result<Value> {
    sync(app).await?;
    let m = app.model.lock().await;
    let gsi = &m.state["gsi"];
    if gsi["heroDemoMode"] == true {
        return Err(Failure::bad("Predictions are disabled in Demo Hero mode"));
    }
    if ongoing(&m) {
        return Err(Failure::conflict(
            "A prediction is already active or locked",
        ));
    }
    let channel = broadcaster(&m, true)?;
    let profile = automatic.map(|(p, _)| p).unwrap_or_else(|| {
        if body["profile"] == "spectator" {
            "spectator"
        } else {
            profile(gsi)
        }
    });
    let cfg = settings(&m, profile);
    let key = context(gsi, profile);
    if let Some((_, expected)) = automatic
        && (!compatible_key(expected, gsi, profile)
            || cfg["autoCreate"] != true
            || !eligible(gsi, profile))
    {
        return Err(Failure::conflict(
            "Game changed before creating the automatic prediction",
        ));
    }
    let matched = match_id(gsi);
    let base: Value = serde_json::from_str(include_str!("../../../src/default-config.json"))
        .expect("bundled defaults");
    let mut entropy = [0u8; 24];
    getrandom::fill(&mut entropy).map_err(|_| Failure::bad("Random generator unavailable"))?;
    let mut numbers = entropy
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| (u64::from_le_bytes(*b) >> 11) as f64 / 9007199254740992.0);
    let draft = dota_game_core::template::draft(
        body,
        cfg,
        profile,
        gsi,
        &m.state["matchIntel"]["players"],
        &base["predictions"]["types"]["win_loss"],
        || numbers.next().unwrap_or(0.5),
    );
    let mut meta = dota_game_core::prediction::creation(
        &draft["meta"],
        &json!({"automatic":automatic.is_some(),"clockTime":gsi["clockTime"]}),
    );
    let w = body
        .get("windowSeconds")
        .filter(|v| !v.is_null())
        .unwrap_or(&cfg["windowSeconds"]);
    let window = w
        .as_i64()
        .or_else(|| w.as_str()?.parse().ok())
        .unwrap_or(30)
        .clamp(30, 1800);
    meta["broadcasterId"] = json!(channel);
    meta["predictionWindowSeconds"] = json!(window);
    let game = s(gsi, "gameState");
    if automatic.is_some()
        || [
            "HERO_SELECTION",
            "STRATEGY_TIME",
            "TEAM_SHOWCASE",
            "PRE_GAME",
            "GAME_IN_PROGRESS",
        ]
        .iter()
        .any(|p| game.contains(p))
    {
        meta["contextKey"] = json!(key);
    } else {
        meta["contextKey"] = Value::Null;
    }
    let payload = dota_game_core::prediction::create_body(
        &json!({"broadcasterId":channel,"title":draft["title"],"yesTitle":draft["yesTitle"],"noTitle":draft["noTitle"],"windowSeconds":window}),
    );
    drop(m);
    let result = helix(app, Method::POST, "predictions", &[], Some(&payload)).await?;
    let item = &result["data"][0];
    if s(item, "id").is_empty() {
        return Err(Failure(
            StatusCode::BAD_GATEWAY,
            "Twitch did not return a prediction".into(),
        ));
    }
    let (created, stale) = app
        .change(|m| {
            record(m, item, &meta, &matched);
            m.event(
                "twitch",
                format!("Prediction created: {}", s(item, "title")),
            );
            m.state["predictionCancelCandidate"] = Value::Null;
            let stale = automatic.is_some()
                && (!compatible_key(&key, &m.state["gsi"], profile)
                    || !eligible(&m.state["gsi"], profile)
                    || settings(m, profile)["autoCreate"] != true);
            if automatic.is_some() && !stale {
                m.state["autoPredictionCreatedKey"] = json!(context(&m.state["gsi"], profile));
            }
            Ok((m.state["activePrediction"].clone(), stale))
        })
        .await?;
    if stale {
        end_locked(app, s(item, "id"), "CANCELED", "").await?;
        return Err(Failure::conflict(
            "Game changed while creating the automatic prediction",
        ));
    }
    Ok(created)
}
pub async fn end(
    State(app): State<App>,
    Path((id, action)): Path<(String, String)>,
    body: Option<Json<Value>>,
) -> Result<Response> {
    let status = match action.as_str() {
        "cancel" => "CANCELED",
        "resolve" => "RESOLVED",
        "lock" => "LOCKED",
        _ => {
            return Err(Failure(
                StatusCode::NOT_FOUND,
                "Unknown prediction action".into(),
            ));
        }
    };
    let _guard = app.auth.operation.try_lock().map_err(|_| Auth::busy())?;
    let win = body
        .as_ref()
        .map(|b| s(&b.0, "winningOutcomeId"))
        .unwrap_or("");
    if status == "RESOLVED" {
        let m = app.model.lock().await;
        if crate::publications::delay(&m) > 0
            || m.state["activePredictionMeta"]["publication"].is_object()
        {
            drop(m);
            let receipt = app
                .change(|m| {
                    broadcaster(m, true)?;
                    if !ongoing(m) || m.state["activePrediction"]["id"] != id {
                        return Err(Failure::conflict("Prediction is no longer active"));
                    }
                    crate::publications::queue_result(m, win, true)
                })
                .await?;
            app.prediction_work.notify_one();
            return Ok(response(receipt));
        }
    }
    Ok(response(end_locked(&app, &id, status, win).await?))
}
pub async fn end_locked(app: &App, id: &str, status: &str, win: &str) -> Result<Value> {
    let channel = broadcaster(&*app.model.lock().await, true)?;
    let mut body = json!({"broadcaster_id":channel, "id":id, "status":status});
    if status == "RESOLVED" {
        if win.is_empty() {
            return Err(Failure::bad("winningOutcomeId is required"));
        }
        body["winning_outcome_id"] = json!(win);
    }
    let result = helix(app, Method::PATCH, "predictions", &[], Some(&body)).await;
    if result.as_ref().is_err_and(|e| e.0 == StatusCode::NOT_FOUND) {
        app.change(|m| {
            if m.state["activePrediction"]["id"] == id {
                clear(m);
            }
            Ok(())
        })
        .await?;
    }
    let result = result?;
    if let Some(item) = result["data"].get(0).filter(|p| p["id"] == id) {
        app.change(|m| {
            if m.state["activePrediction"]["id"] == id {
                let meta = m.state["activePredictionMeta"].clone();
                let mid = m.state["activePredictionMatchId"].clone();
                m.event("twitch", format!("Prediction {}", status.to_lowercase()));
                if active_state(item) {
                    record(m, item, &meta, &mid);
                } else {
                    clear(m);
                }
            }
            Ok(())
        })
        .await?;
    }
    Ok(result)
}
