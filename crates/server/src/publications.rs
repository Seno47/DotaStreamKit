//! Delay public Twitch messages and prediction outcomes without delaying local game state.
use crate::{
    App, Model,
    twitch_auth::{self, s},
    twitch_http::{Failure, Result},
    twitch_predictions::{end_locked, settings, sync},
};
use chrono::Utc;
use dota_game_core::{automation, prediction};
use serde_json::{Value, json};
use std::time::Duration;

pub fn delay(m: &Model) -> i64 {
    let cfg = &m.config["broadcast"];
    if cfg["spoilerFree"] == true {
        cfg["delaySeconds"].as_i64().unwrap_or(120).clamp(1, 1800)
    } else {
        0
    }
}
pub fn queue_chat(m: &mut Model, payload: Value, seconds: i64) -> Result<Value> {
    let stream = m.state["twitch"]["streamId"].clone();
    let queue = &mut m.state["delayedChat"];
    if !queue.is_array() {
        *queue = json!([]);
    }
    let queue = queue.as_array_mut().unwrap();
    if queue.len() >= 100 {
        return Err(Failure::conflict("Delayed chat queue is full"));
    }
    let due = Utc::now().timestamp_millis() + seconds * 1000;
    queue.push(json!({"dueAt":due,"payload":payload,"stream":stream}));
    Ok(json!({"queued":true,"dueAt":due}))
}
pub(super) async fn deliver_chat(app: &App) -> Result<()> {
    let now = Utc::now().timestamp_millis();
    let m = app.model.lock().await;
    let Some(index) = m.state["delayedChat"].as_array().and_then(|q| {
        q.iter()
            .position(|v| v["dueAt"].as_i64().is_some_and(|d| d <= now))
    }) else {
        return Ok(());
    };
    let refresh_presence = m.state["delayedChat"][index]["stream"].is_string()
        && m.state["delayedChat"][index]["dueAt"]
            .as_i64()
            .is_some_and(|due| now.saturating_sub(due) <= 300_000)
        && m.stream["checkedAt"].is_null()
        && !s(&m.token, "accessToken").is_empty();
    drop(m);
    if refresh_presence {
        crate::twitch_routes::refresh_stream(app).await?;
    }
    // Remove before sending: an ambiguous network response must not duplicate a chat post.
    let payload = app
        .change(|m| {
            let Some(queue) = m.state["delayedChat"]
                .as_array_mut()
                .filter(|q| index < q.len())
            else {
                return Ok(None);
            };
            let item = queue.remove(index);
            let p = &item["payload"];
            if p["sender_id"] != m.token["broadcasterId"]
                || p["broadcaster_id"] != twitch_auth::target(m).0
                || (item["stream"].is_string() && m.state["twitch"]["streamId"] != item["stream"])
                || now.saturating_sub(item["dueAt"].as_i64().unwrap_or(0)) > 300_000
                || s(&m.token, "accessToken").is_empty()
            {
                m.event(
                    "twitch",
                    "Delayed chat message expired or its channel changed",
                );
                return Ok(None);
            }
            Ok(Some(p.clone()))
        })
        .await?;
    if let Some(p) = payload
        && let Err(e) = crate::twitch_routes::send_chat(app, &p).await
    {
        app.change(|m| {
            m.event("twitch", format!("Delayed chat delivery failed: {e}"));
            Ok(())
        })
        .await?;
    }
    Ok(())
}

pub async fn run(app: App) {
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let _guard = app.auth.operation.lock().await;
        if let Err(e) = deliver_chat(&app).await {
            eprintln!("Delayed Twitch chat: {e}");
        }
        if let Err(e) = crate::highlights::send_next(&app).await {
            eprintln!("Twitch marker: {e}");
        }
    }
}

pub fn queue_result(m: &mut Model, winner: &str, manual: bool) -> Result<Value> {
    let active = &m.state["activePrediction"];
    if winner.is_empty()
        || !active["outcomes"]
            .as_array()
            .is_some_and(|a| a.iter().any(|o| o["id"] == winner))
    {
        return Err(Failure::bad("Unknown winning outcome"));
    }
    let meta = &m.state["activePredictionMeta"];
    if meta["unscoredMatch"] == true || meta["historyStatus"] == "pending" {
        return Err(Failure::conflict("Match result has not been confirmed"));
    }
    let prior = &meta["publication"];
    if prior.is_object() && (!manual || (prior["manual"] == true && prior["winner"] == winner)) {
        return Ok(prior.clone());
    }
    let due = if prior["winner"] == winner {
        prior["dueAt"].as_i64()
    } else {
        None
    }
    .unwrap_or_else(|| Utc::now().timestamp_millis() + delay(m) * 1000);
    let item = json!({"queued":true,"id":active["id"],"winner":winner,"manual":manual,
        "dueAt":due});
    m.state["activePredictionMeta"]["publication"] = item.clone();
    if m.state["activePredictionRecovery"].is_object() {
        m.state["activePredictionRecovery"]["meta"] = m.state["activePredictionMeta"].clone();
    }
    Ok(item)
}
pub fn observe_result(m: &mut Model) {
    let meta = &m.state["activePredictionMeta"];
    if delay(m) == 0
        || meta["publication"].is_object()
        || meta["unscoredMatch"] == true
        || meta["historyStatus"] == "pending"
        || !m.state["predictionCancelCandidate"].is_null()
        || settings(m, automation::owner(meta))["autoResolve"] != true
    {
        return;
    }
    let g = &m.state["gsi"];
    if meta["historyStatus"] != "confirmed"
        && !(automation::matches(meta, &m.state["activePredictionMatchId"], g)
            && crate::match_result::can_settle(g))
    {
        return;
    }
    let result = s(meta, "latchedResult");
    if !matches!(result, "yes" | "no") {
        return;
    }
    let choice = crate::twitch_predictions::winning_outcome(&m.state["activePrediction"], result)
        .map(str::to_owned);
    if let Some(winner) = choice {
        let _ = queue_result(m, &winner, false);
    }
}
pub async fn deliver_result(app: &App, id: &str) -> Result<()> {
    // Twitch or a moderator may have canceled the prediction while the timer was running.
    sync(app).await?;
    let m = app.model.lock().await;
    let meta = &m.state["activePredictionMeta"];
    let item = &meta["publication"];
    let active = &m.state["activePrediction"];
    let cfg = settings(&m, automation::owner(meta));
    if active["id"] != id
        || item["id"] != id
        || meta["unscoredMatch"] == true
        || meta["historyStatus"] == "pending"
        || !m.state["predictionCancelCandidate"].is_null()
        || (item["manual"] != true && cfg["autoResolve"] != true)
        || !item["dueAt"]
            .as_i64()
            .is_some_and(|d| d <= Utc::now().timestamp_millis())
    {
        return Ok(());
    }
    let mut status = "RESOLVED";
    if item["manual"] != true && cfg["cancelUncontestedPrediction"] == true {
        let Some(points) = prediction::points(active) else {
            return Ok(());
        };
        if points.contains(&0.) {
            status = "CANCELED";
        }
    }
    let winner = s(item, "winner").to_owned();
    drop(m);
    end_locked(app, id, status, &winner).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_unscored_signal_withdraws_scheduled_result() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = Model::load(dir.path(), 37273, false).unwrap();
        m.config["broadcast"]["spoilerFree"] = json!(true);
        m.config["predictions"]["autoResolve"] = json!(true);
        m.config["predictions"]["autoCancelInvalidGame"] = json!(true);
        m.state["activePrediction"] = json!({"id":"p","status":"LOCKED","outcomes":[{"id":"y","kind":"yes"},{"id":"n","kind":"no"}]});
        m.state["activePredictionMeta"] =
            json!({"type":"win_loss","profile":"own","contextKey":"own:match:71"});
        m.state["activePredictionMatchId"] = json!("71");
        let mut packet = json!({"map":{"matchid":"71","clock_time":1200,"game_state":"POST_GAME","win_team":"radiant"},"player":{"activity":"playing","team_name":"radiant"}});
        m.ingest(&packet);
        assert_eq!(
            m.state["activePredictionMeta"]["publication"]["winner"],
            "y"
        );
        packet["map"]["is_scored"] = json!(false);
        m.ingest(&packet);
        assert!(m.state["activePredictionMeta"]["publication"].is_null());
        assert_eq!(
            m.state["predictionCancelCandidate"]["kind"],
            "unscored_match"
        );
    }
}
