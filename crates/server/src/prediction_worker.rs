//! Observe every GSI update synchronously and serialize external Twitch transitions in the background.
use crate::{
    App, Model, now,
    twitch_auth::{helix, ongoing, s},
    twitch_http::Result,
    twitch_predictions::{create_locked, end_locked, settings, sync},
    twitch_routes::{broadcaster, refresh_stream},
};
use dota_game_core::{automation as rules, prediction};
use reqwest::Method;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
fn age(v: &Value) -> Option<i64> {
    Some(
        chrono::Utc::now().timestamp_millis()
            - chrono::DateTime::parse_from_rfc3339(v.as_str()?)
                .ok()?
                .timestamp_millis(),
    )
}
fn candidate(m: &mut Model, mut next: Value) {
    let old = &m.state["predictionCancelCandidate"];
    if next.is_null() {
        m.state["predictionCancelCandidate"] = Value::Null;
        return;
    }
    next["predictionId"] = m.state["activePrediction"]["id"].clone();
    next["protectContested"] = json!(next["protectContested"] == true);
    if next.get("kind").is_none() {
        next["kind"] = Value::Null;
    }
    next["since"] = if old["reason"] == next["reason"]
        && old["predictionId"] == next["predictionId"]
        && old["matchId"] == next["matchId"]
    {
        old["since"].clone()
    } else {
        json!(now())
    };
    m.state["predictionCancelCandidate"] = next;
}
pub fn observe(m: &mut Model, previous: &Value) {
    let g = m.state["gsi"].clone();
    rules::bind(&mut m.state, &g);
    if !ongoing(m) {
        m.state["predictionCancelCandidate"] = Value::Null;
        return;
    }
    let meta = &m.state["activePredictionMeta"];
    let id = &m.state["activePredictionMatchId"];
    let same_game = rules::matches(meta, id, &g);
    let invalid = meta["unscoredMatch"] == true
        || (same_game
            && (crate::match_result::unscored(&g)
                || (crate::match_result::short(&g) && crate::match_history::id(&g).is_none())));
    if !invalid
        && same_game
        && crate::match_result::short(&g)
        && !m.state["activePredictionMeta"]["historyMatchId"].is_string()
        && let Some(id) = crate::match_history::id(&g)
    {
        let meta = &mut m.state["activePredictionMeta"];
        meta["historyMatchId"] = json!(id.to_string());
        meta["historyStatus"] = json!("pending");
    }
    let meta = &m.state["activePredictionMeta"];
    let id = &m.state["activePredictionMatchId"];
    let cfg = settings(m, rules::owner(meta));
    let waiting = meta["historyStatus"].is_string();
    let cancel = if cfg["autoCancelInvalidGame"] != true {
        Value::Null
    } else if invalid {
        json!({"kind":"unscored_match","reason":"match was unscored or ended before 5:00","delaySeconds":0,"matchId":id})
    } else if waiting || meta["publication"].is_object() {
        Value::Null
    } else {
        let raw = rules::cancel(meta, id, cfg, previous, &g);
        if raw.is_null() && prediction::continue_left(&m.state["predictionCancelCandidate"], &g) {
            m.state["predictionCancelCandidate"].clone()
        } else {
            raw
        }
    };
    if invalid {
        m.state["activePredictionMeta"]["publication"] = Value::Null;
        m.state["activePredictionMeta"]["unscoredMatch"] = json!(true);
        m.state["activePredictionMeta"]["latchedResult"] = Value::Null;
    } else if !waiting
        && same_game
        && (g["inGameScreen"] == true || crate::match_result::can_settle(&g))
        && !matches!(meta["latchedResult"].as_str(), Some("yes" | "no"))
    {
        let outcome = crate::match_result::player_result(&g);
        if let Some(result) = prediction::result(meta, &g, outcome) {
            m.state["activePredictionMeta"]["latchedResult"] = json!(result);
            m.state["activePredictionMeta"]["latchedAt"] = json!(now());
        }
    }
    candidate(m, cancel);
    crate::publications::observe_result(m);
    if m.state["activePredictionRecovery"].is_object() {
        m.state["activePredictionRecovery"]["meta"] = m.state["activePredictionMeta"].clone();
    }
}
pub fn disconnected(m: &mut Model) {
    if !ongoing(m)
        || m.state["activePredictionMeta"]["publication"].is_object()
        || m.state["activePredictionMeta"]["unscoredMatch"] == true
        || m.state["activePredictionMeta"]["historyStatus"].is_string()
    {
        return;
    }
    let cfg = settings(m, rules::owner(&m.state["activePredictionMeta"]));
    let id = &m.state["activePredictionMatchId"];
    let g = &m.state["gsi"];
    if cfg["autoCancelInvalidGame"] == true && (!id.is_null() || !g["activeMatchId"].is_null()) {
        let c = json!({"reason":"GSI stopped during an active match","protectContested":true,"delaySeconds":cfg["autoCancelDisconnectSeconds"],"matchId":if !id.is_null(){id.clone()}else{rules::match_id(g)}});
        candidate(m, c);
    }
}
fn claim(
    attempts: &mut HashMap<(String, &'static str), Instant>,
    id: &str,
    action: &'static str,
) -> bool {
    attempts.retain(|_, at| at.elapsed() < Duration::from_secs(15));
    match attempts.entry((id.into(), action)) {
        std::collections::hash_map::Entry::Vacant(entry) => {
            entry.insert(Instant::now());
            true
        }
        _ => false,
    }
}
pub async fn tick(
    app: &App,
    attempts: &mut HashMap<(String, &'static str), Instant>,
) -> Result<()> {
    let m = app.model.lock().await;
    if s(&m.token, "accessToken").is_empty() {
        return Ok(());
    }
    let do_sync = (!m.state["activePredictionRecovery"].is_null() || ongoing(&m))
        && age(&m.state["activePredictionSyncedAt"]).is_none_or(|v| v >= 15000);
    drop(m);
    if do_sync {
        sync(app).await?;
    }
    let m = app.model.lock().await;
    let g = &m.state["gsi"];
    if ongoing(&m) {
        let active = &m.state["activePrediction"];
        let id = s(active, "id").to_owned();
        let meta = &m.state["activePredictionMeta"];
        let cfg = settings(&m, rules::owner(meta));
        let c = &m.state["predictionCancelCandidate"];
        let due = c["predictionId"] == id
            && age(&c["since"])
                .is_some_and(|ms| ms >= c["delaySeconds"].as_i64().unwrap_or(0) * 1000);
        if cfg["autoCancelInvalidGame"] == true && due && claim(attempts, &id, "cancel") {
            let original = c.clone();
            drop(m);
            sync(app).await?;
            let m = app.model.lock().await;
            let active = &m.state["activePrediction"];
            let candidate = &m.state["predictionCancelCandidate"];
            if active["id"] != id
                || candidate["reason"] != original["reason"]
                || candidate["since"] != original["since"]
            {
                return Ok(());
            }
            let safe = original["protectContested"] != true
                || prediction::points(active).is_some_and(|p| p.contains(&0.0));
            drop(m);
            if safe {
                end_locked(app, &id, "CANCELED", "").await?;
            }
            return Ok(());
        }
        let confirmed = meta["historyStatus"] == "confirmed";
        if !c.is_null() || meta["unscoredMatch"] == true {
            return Ok(());
        }
        if meta["historyStatus"] == "pending" {
            if active["status"] == "ACTIVE" && claim(attempts, &id, "lock") {
                drop(m);
                end_locked(app, &id, "LOCKED", "").await?;
            }
            return Ok(());
        }
        if let Some(due) = meta["publication"]["dueAt"].as_i64() {
            if active["status"] == "ACTIVE" && claim(attempts, &id, "lock") {
                drop(m);
                end_locked(app, &id, "LOCKED", "").await?;
            } else if active["status"] == "LOCKED"
                && chrono::Utc::now().timestamp_millis() >= due
                && claim(attempts, &id, "publish")
            {
                drop(m);
                crate::publications::deliver_result(app, &id).await?;
            }
            return Ok(());
        }
        if !confirmed && !rules::matches(meta, &m.state["activePredictionMatchId"], g) {
            return Ok(());
        }
        if !confirmed
            && prediction::should_lock(active, meta, cfg, g)
            && claim(attempts, &id, "lock")
        {
            drop(m);
            end_locked(app, &id, "LOCKED", "").await?;
            app.prediction_work.notify_one();
            return Ok(());
        }
        let result = s(meta, "latchedResult").to_owned();
        if (!confirmed && !crate::match_result::can_settle(g))
            || cfg["autoResolve"] != true
            || !matches!(result.as_str(), "yes" | "no")
            || !claim(attempts, &id, "resolve")
        {
            return Ok(());
        }
        let uncontested = cfg["cancelUncontestedPrediction"] == true;
        if crate::publications::delay(&m) > 0 {
            drop(m);
            app.change(|m| {
                crate::publications::observe_result(m);
                Ok(())
            })
            .await?;
            app.prediction_work.notify_one();
            return Ok(());
        }
        drop(m);
        if uncontested {
            sync(app).await?;
        }
        let m = app.model.lock().await;
        let active = &m.state["activePrediction"];
        if active["id"] != id
            || (!confirmed && !crate::match_result::can_settle(&m.state["gsi"]))
            || !m.state["predictionCancelCandidate"].is_null()
            || m.state["activePredictionMeta"]["unscoredMatch"] == true
            || m.state["activePredictionMeta"]["latchedResult"] != result
            || (confirmed && m.state["activePredictionMeta"]["historyStatus"] != "confirmed")
            || (!confirmed
                && !rules::matches(
                    &m.state["activePredictionMeta"],
                    &m.state["activePredictionMatchId"],
                    &m.state["gsi"],
                ))
        {
            return Ok(());
        }
        if uncontested {
            let Some(p) = prediction::points(active) else {
                return Ok(());
            };
            if p.contains(&0.) {
                drop(m);
                end_locked(app, &id, "CANCELED", "").await?;
                return Ok(());
            }
        }
        let win = crate::twitch_predictions::winning_outcome(active, &result).map(String::from);
        drop(m);
        if let Some(win) = win {
            end_locked(app, &id, "RESOLVED", &win).await?;
        }
        return Ok(());
    }
    let p = rules::profile(g);
    let key = rules::context(g, p);
    let cfg = settings(&m, p);
    if g["connected"] != true
        || cfg["autoCreate"] != true
        || !rules::eligible(g, p)
        || m.state["autoPredictionCreatedKey"] == key
        || m.state["autoPredictionSuppressedKey"] == key
    {
        return Ok(());
    }
    let attempt = &m.state["lastAutoPredictionAttempt"];
    if attempt["key"] == key && age(&attempt["at"]).is_some_and(|ms| ms < 30000) {
        return Ok(());
    }
    let forced = cfg["forceStreamOnline"] == true;
    let channel = broadcaster(&m, true)?;
    let fresh = age(&m.stream["checkedAt"]).is_some_and(|ms| ms < 60000);
    let id = rules::match_id(g);
    drop(m);
    app.change(|m| {
        m.state["lastAutoPredictionAttempt"] =
            json!({"key":key,"profile":p,"matchId":id,"at":now()});
        Ok(())
    })
    .await?;
    if !forced && !fresh {
        refresh_stream(app).await?;
    }
    let m = app.model.lock().await;
    if (!forced && m.state["twitch"]["isLive"] != true)
        || !rules::compatible_key(&key, &m.state["gsi"], p)
    {
        return Ok(());
    }
    drop(m);
    let feed = helix(
        app,
        Method::GET,
        "predictions",
        &[("broadcaster_id", &channel), ("first", "20")],
        None,
    )
    .await?;
    if feed["data"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|v| matches!(v["status"].as_str(), Some("ACTIVE" | "LOCKED")))
    {
        app.change(|m| {
            if rules::compatible_key(&key, &m.state["gsi"], p) {
                m.state["autoPredictionSuppressedKey"] = json!(rules::context(&m.state["gsi"], p));
            }
            Ok(())
        })
        .await?;
    } else {
        create_locked(app, &json!({}), Some((p, &key))).await?;
    }
    Ok(())
}
pub async fn run(app: App) {
    let mut attempts = HashMap::new();
    loop {
        tokio::select! {_=app.prediction_work.notified()=>(),_=tokio::time::sleep(Duration::from_secs(5))=>()}
        let _guard = app.auth.operation.lock().await;
        if let Err(e) = tick(&app, &mut attempts).await {
            eprintln!("Twitch prediction automation: {e}");
        }
    }
}
