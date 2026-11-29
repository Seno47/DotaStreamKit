//! Detect highlight moments from successive live observations. The first packet is a baseline.
use crate::{
    App, Model, match_history, now,
    twitch_auth::{self, MARKER_SCOPE, helix},
    twitch_http::Result,
};
use chrono::Utc;
use reqwest::Method;
use serde_json::{Value, json};

#[derive(Clone, Default)]
pub struct Tracker {
    game: Option<u64>,
    clock: i64,
    // Personal kill total with the game and wall clocks of that observation.
    kills: Option<(u64, i64, i64)>,
    last_kill: Option<i64>,
    chain: u64,
    seen: i64,
    roshan: String,
    roshan_active: bool,
}

fn add(m: &mut Model, game: u64, clock: i64, kind: &str, key: &str) {
    let twitch = &m.state["twitch"];
    let channel = twitch_auth::target(m).0.to_owned();
    let stream = twitch["streamId"].clone();
    let marker_delay = m.config["broadcast"]["markerDelaySeconds"]
        .as_i64()
        .unwrap_or(0)
        .clamp(0, 1800);
    let can_send = m.config["broadcast"]["twitchMarkers"] == true
        && twitch["isLive"] == true
        && stream.is_string()
        && !channel.is_empty()
        && twitch["scopes"]
            .as_array()
            .is_some_and(|a| a.iter().any(|s| s == MARKER_SCOPE));
    let list = &mut m.state["highlights"];
    if !list.is_array() {
        *list = json!([]);
    }
    let list = list.as_array_mut().unwrap();
    if list.iter().any(|h| {
        h["id"] == key
            || (kind == "roshan"
                && h["kind"] == kind
                && h["matchId"] == game
                && h["clock"].as_i64().is_some_and(|c| (c - clock).abs() < 450))
    }) {
        return;
    }
    list.insert(
        0,
        json!({"id":key,"kind":kind,"matchId":game,"clock":clock,"at":now(),
        "kills":if kind=="kills" {Some(2)} else {None}, "channel":channel,"stream":stream,
        "markerDue":Utc::now().timestamp()+marker_delay, "delivery":if can_send {"pending"} else {"local"}}),
    );
    list.truncate(100);
}

pub fn observe(m: &mut Model, packet: &Value, g: &Value, intel: &Value) {
    let live = g["gameState"]
        .as_str()
        .is_some_and(|s| s.ends_with("GAME_IN_PROGRESS"));
    let clock = g["clockTime"].as_f64().map(|n| n as i64);
    let (Some(game), Some(clock)) = (match_history::id(g), clock) else {
        m.highlight_tracker = Tracker::default();
        return;
    };
    if m.config["broadcast"]["highlights"] != true
        || !live
        || g["heroDemoMode"] == true
        || g["leftGameView"] == true
        || clock < 0
    {
        m.highlight_tracker = Tracker::default();
        return;
    }
    let now = Utc::now().timestamp();
    let kills = if g["playerActivity"] == "playing" {
        let v = &packet["player"]["kills"];
        v.as_u64().or_else(|| v.as_str()?.parse().ok())
    } else {
        None
    };
    let signal = intel["lastRoshanEventKey"].as_str().unwrap_or("");
    let roshan_active = intel["roshanSignalActive"] == true;
    let tracker = &mut m.highlight_tracker;
    if tracker.game != Some(game)
        || clock < tracker.clock
        || clock - tracker.clock > 35
        || now - tracker.seen > 40
    {
        *tracker = Tracker {
            game: Some(game),
            clock,
            kills: kills.map(|total| (total, clock, now)),
            seen: now,
            roshan: signal.to_owned(),
            roshan_active,
            ..Tracker::default()
        };
        return;
    }
    let mut chain = None;
    if let Some(kills) = kills {
        if let Some((last, last_clock, last_seen)) = tracker.kills
            && kills != last
        {
            let gained = kills.saturating_sub(last);
            // An AoE can kill several heroes in one GSI packet. Only trust a jump
            // when both clocks show that the counter was sampled immediately before.
            let simultaneous = (2..=5).contains(&gained)
                && clock - last_clock <= 2
                && (0..=2).contains(&(now - last_seen));
            if (gained == 1 && clock - last_clock <= 35 && (0..=40).contains(&(now - last_seen)))
                || simultaneous
            {
                let prior = if tracker.last_kill.is_some_and(|at| clock - at <= 18) {
                    tracker.chain
                } else {
                    0
                };
                tracker.chain = prior + gained;
                tracker.last_kill = Some(clock);
                if tracker.chain >= 2 {
                    chain = Some((kills, tracker.chain, prior < 2));
                }
            } else {
                tracker.chain = 0;
                tracker.last_kill = None;
            }
        }
        tracker.kills = Some((kills, clock, now));
    } else if g["playerActivity"] != "playing" {
        tracker.kills = None;
        tracker.last_kill = None;
        tracker.chain = 0;
    }
    let roshan_at = intel["roshan"]["killedAt"]
        .as_f64()
        .map(|n| n as i64)
        .filter(|at| {
            (0..=12).contains(&(clock - at))
                && signal.starts_with("roshan_killed|")
                && (signal != tracker.roshan || (roshan_active && !tracker.roshan_active))
        });
    tracker.roshan = signal.to_owned();
    tracker.roshan_active = roshan_active;
    tracker.clock = clock;
    tracker.seen = now;
    if let Some(at) = roshan_at {
        add(m, game, at, "roshan", &format!("{game}:roshan:{at}"));
    }
    if let Some((kills, count, new_marker)) = chain {
        let key = format!("{game}:kills:{}", kills - count + 1);
        if new_marker {
            add(m, game, clock, "kills", &key);
        }
        if let Some(entry) = m.state["highlights"]
            .as_array_mut()
            .and_then(|a| a.iter_mut().find(|e| e["id"] == key))
        {
            entry["kills"] = json!(count);
        }
    }
}

pub async fn send_next(app: &App) -> Result<()> {
    let now = Utc::now().timestamp();
    let m = app.model.lock().await;
    let Some(entry) = m.state["highlights"]
        .as_array()
        .and_then(|a| {
            a.iter().rev().find(|v| {
                v["delivery"] == "pending"
                    && v["markerDue"].as_i64().is_some_and(|when| when <= now)
            })
        })
        .cloned()
    else {
        return Ok(());
    };
    let id = entry["id"].clone();
    let fresh = entry["markerDue"]
        .as_i64()
        .is_some_and(|due| now.saturating_sub(due) <= 30);
    let enabled = m.config["broadcast"]["highlights"] == true
        && m.config["broadcast"]["twitchMarkers"] == true;
    let stream_recent = m.stream["checkedAt"]
        .as_str()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .is_some_and(|t| (0..=15).contains(&(now - t.timestamp())));
    if fresh
        && enabled
        && !stream_recent
        && !twitch_auth::target(&m).0.is_empty()
        && !twitch_auth::s(&m.token, "accessToken").is_empty()
    {
        drop(m);
        crate::twitch_routes::refresh_stream(app).await?;
        return Ok(());
    }
    let send = fresh
        && enabled
        && m.state["twitch"]["isLive"] == true
        && m.state["twitch"]["streamId"] == entry["stream"]
        && entry["channel"] == twitch_auth::target(&m).0;
    drop(m);
    // Claim before POST. Twitch cannot deduplicate a marker after an ambiguous response.
    let update = |m: &mut Model, status: &str, position: Option<u64>| {
        if let Some(h) = m.state["highlights"]
            .as_array_mut()
            .and_then(|a| a.iter_mut().find(|h| h["id"] == id))
        {
            h["delivery"] = json!(status);
            h["vodSeconds"] = json!(position);
        }
    };
    app.change(|m| {
        update(m, if send { "unconfirmed" } else { "local" }, None);
        Ok(())
    })
    .await?;
    if !send {
        return Ok(());
    }
    let clock = entry["clock"].as_i64().unwrap_or(0);
    let label = if entry["kind"] == "roshan" {
        "Roshan"
    } else {
        "Multi-kill"
    };
    let body = json!({"user_id":entry["channel"],"description":format!("{label} | Dota {}:{:02} | Match {}",clock/60,clock%60,entry["matchId"])});
    let result = helix(app, Method::POST, "streams/markers", &[], Some(&body)).await?;
    if let Some(pos) = result["data"][0]["position_seconds"].as_u64() {
        app.change(|m| {
            update(m, "sent", Some(pos));
            Ok(())
        })
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(m: &mut Model, game: &str, clock: i64, kills: u64, events: Value) {
        m.ingest(&json!({"map":{"game_state":"GAME_IN_PROGRESS","clock_time":clock,"matchid":game},
            "player":{"activity":"playing","kills":kills,"team_name":"radiant"},"hero":{"id":14},"events":events}));
    }
    #[test]
    fn marks_real_changes_and_ignores_replays_reconnects_and_new_match_baselines() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = Model::load(dir.path(), 37273, false).unwrap();
        sample(&mut m, "51", 200, 4, Value::Null);
        m.update_config(&json!({"broadcast":{"highlights":true}}));
        sample(&mut m, "51", 210, 10, Value::Null);
        sample(&mut m, "51", 212, 11, Value::Null);
        let rosh = json!([{"event_type":"roshan_killed","game_time":220,"id":3}]);
        sample(&mut m, "51", 220, 12, rosh.clone());
        sample(&mut m, "51", 220, 12, rosh.clone());
        sample(&mut m, "51", 226, 13, rosh.clone());
        let items = m.state["highlights"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["kills"], 3);
        assert_eq!(items[1]["kind"], "roshan");
        assert_eq!(items[1]["delivery"], "local");
        crate::store::save(&dir.path().join("state.json"), &m.state).unwrap();
        crate::store::save(&dir.path().join("config.json"), &m.config).unwrap();
        let mut m = Model::load(dir.path(), 37273, false).unwrap();
        sample(&mut m, "51", 230, 13, rosh.clone());
        sample(&mut m, "51", 231, 13, rosh);
        sample(&mut m, "51", 400, 20, Value::Null);
        sample(&mut m, "51", 403, 21, Value::Null);
        sample(&mut m, "52", 10, 3, Value::Null);
        sample(&mut m, "52", 11, 4, Value::Null);
        assert_eq!(m.state["highlights"].as_array().unwrap().len(), 2);
        sample(&mut m, "53", 100, 4, Value::Null);
        sample(&mut m, "53", 101, 7, Value::Null);
        sample(&mut m, "53", 101, 7, Value::Null);
        assert_eq!(m.state["highlights"].as_array().unwrap().len(), 3);
        assert_eq!(m.state["highlights"][0]["kills"], 3);
    }
}
