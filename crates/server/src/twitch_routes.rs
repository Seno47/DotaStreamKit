//! Broadcaster selection, chat and stream presence.
use crate::{
    App, Model, now, response,
    twitch_auth::{self, Auth, helix, hydrate, ongoing, s, target},
    twitch_http::{Failure, Result},
};
use axum::{Json, extract::State, http::StatusCode, response::Response};
use reqwest::Method;
use serde_json::{Value, json};
use std::time::Duration;

pub fn broadcaster(m: &Model, require_owner: bool) -> Result<String> {
    if s(&m.token, "accessToken").is_empty() {
        return Err(Failure::disconnected());
    }
    let (id, _) = target(m);
    if id.is_empty() {
        return Err(Failure::bad(
            "Target Twitch channel is not resolved. Save or resolve the streamer login first.",
        ));
    }
    if require_owner && m.token["broadcasterId"] != id {
        return Err(Failure::bad(
            "Predictions require OAuth from the target broadcaster. Reconnect Twitch while signed in as that channel.",
        ));
    }
    Ok(id.into())
}
pub async fn predictions(State(app): State<App>) -> Result<Response> {
    let _guard = app.auth.operation.try_lock().map_err(|_| Auth::busy())?;
    let id = broadcaster(&*app.model.lock().await, true)?;
    Ok(response(
        helix(
            &app,
            Method::GET,
            "predictions",
            &[("broadcaster_id", &id)],
            None,
        )
        .await?,
    ))
}
pub async fn chat(State(app): State<App>, Json(body): Json<Value>) -> Result<Response> {
    let _guard = app.auth.operation.try_lock().map_err(|_| Auth::busy())?;
    let text = s(&body, "message").trim();
    if text.is_empty() || text.encode_utf16().count() > 500 {
        return Err(Failure::bad(
            "Message must contain between 1 and 500 characters",
        ));
    }
    let m = app.model.lock().await;
    let id = broadcaster(&m, false)?;
    if !m.token["scopes"]
        .as_array()
        .is_some_and(|a| a.iter().any(|scope| scope == "user:write:chat"))
    {
        return Err(Failure::bad("Reconnect Twitch to grant user:write:chat"));
    }
    let payload = json!({"broadcaster_id":id,"sender_id":m.token["broadcasterId"],"message":text});
    let delay = crate::publications::delay(&m);
    drop(m);
    if delay > 0 {
        let receipt = app
            .change(|m| crate::publications::queue_chat(m, payload, delay))
            .await?;
        return Ok(response(receipt));
    }
    Ok(response(send_chat(&app, &payload).await?))
}
pub async fn send_chat(app: &App, payload: &Value) -> Result<Value> {
    let result = helix(app, Method::POST, "chat/messages", &[], Some(payload)).await?;
    if let Some(first) = result["data"].get(0)
        && first["is_sent"] == false
    {
        return Err(Failure::bad(
            first["drop_reason"]["message"]
                .as_str()
                .unwrap_or("Twitch did not send the chat message"),
        ));
    }
    app.change(|m| {
        m.event(
            "twitch",
            format!("Chat message sent: {}", s(payload, "message")),
        );
        Ok(())
    })
    .await?;
    Ok(result)
}
pub async fn lookup(app: &App, login: &str) -> Result<Value> {
    let normalized = login.trim().trim_start_matches('@').to_lowercase();
    if normalized.is_empty() {
        return Err(Failure::bad("Streamer login is required"));
    }
    let result = helix(app, Method::GET, "users", &[("login", &normalized)], None).await?;
    let user = &result["data"][0];
    if s(user, "id").is_empty() || s(user, "login").is_empty() {
        return Err(Failure(
            StatusCode::NOT_FOUND,
            "Twitch channel was not found".into(),
        ));
    }
    Ok(
        json!({"id":user["id"],"login":user["login"],"displayName":user["display_name"].as_str().unwrap_or(s(user,"login"))}),
    )
}
pub async fn resolve_change(app: &App, patch: &Value) -> Result<Option<Value>> {
    if !patch.is_object() {
        return Ok(None);
    }
    let m = app.model.lock().await;
    let old = &m.config["twitch"];
    let mut new = old.clone();
    crate::store::merge(&mut new, patch);
    dota_game_core::config::section("twitch", &mut new, &Value::Null, cfg!(windows), 0);
    let changed = old["channelMode"] != new["channelMode"]
        || old["targetChannelLogin"] != new["targetChannelLogin"];
    let client = old["clientId"] != new["clientId"];
    if (changed || client) && ongoing(&m) {
        return Err(Failure::conflict(
            "Resolve or cancel the active prediction before changing Twitch settings",
        ));
    }
    if !changed
        || client
        || new["channelMode"] != "separate"
        || s(&m.token, "accessToken").is_empty()
        || s(&new, "targetChannelLogin").is_empty()
    {
        return Ok(None);
    }
    drop(m);
    lookup(app, s(&new, "targetChannelLogin")).await.map(Some)
}
pub fn apply_user(m: &mut Model, user: &Value) {
    let c = &mut m.config["twitch"];
    for (key, field) in [
        ("targetChannelLogin", "login"),
        ("targetBroadcasterLogin", "login"),
        ("targetBroadcasterId", "id"),
    ] {
        c[key] = user[field].clone();
    }
    m.stream = Value::Null;
    hydrate(m);
}
pub async fn resolve(State(app): State<App>, Json(body): Json<Value>) -> Result<Response> {
    let _guard = app.auth.operation.try_lock().map_err(|_| Auth::busy())?;
    let m = app.model.lock().await;
    if ongoing(&m) {
        return Err(Failure::conflict(
            "Resolve or cancel the active prediction before changing the Twitch channel",
        ));
    }
    let raw = s(&body, "login");
    let login = if raw.is_empty() {
        s(&m.config["twitch"], "targetChannelLogin")
    } else {
        raw
    }
    .to_owned();
    drop(m);
    let user = lookup(&app, &login).await?;
    app.change(|m| {
        apply_user(m, &user);
        Ok(())
    })
    .await?;
    Ok(response(json!({"ok":true,"user":user})))
}
pub async fn refresh_stream(app: &App) -> Result<()> {
    let id = {
        let m = app.model.lock().await;
        if s(&m.token, "accessToken").is_empty() {
            return Ok(());
        }
        let id = target(&m).0.to_owned();
        if id.is_empty() {
            return Ok(());
        }
        id
    };
    let result = helix(
        app,
        Method::GET,
        "streams",
        &[("user_id", &id), ("first", "1")],
        None,
    )
    .await?;
    let live = result["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["user_id"] == id && r["type"] == "live");
    app.change(|m|{
        if twitch_auth::target(m).0!=id{return Ok(())}
        let checked=now();let stream=live.unwrap_or(&Value::Null);
        m.stream=json!({"broadcasterId":id,"isLive":live.is_some(),"streamId":stream["id"],"gameName":stream["game_name"],"title":stream["title"],"checkedAt":checked});
        hydrate(m);
        if m.config["protection"]["matchIntel"]["showStreamerStats"]==true{
            let stats=&m.state["streamerStats"];let elapsed=stats["offlineSince"].as_str().and_then(|s|chrono::DateTime::parse_from_rfc3339(s).ok()).map_or(f64::NAN,|t|(chrono::Utc::now().timestamp_millis()-t.timestamp_millis())as f64);
            m.state["streamerStats"]=dota_game_core::stats::presence(stats,&json!(live.is_some()),&checked,elapsed,&json!({"streamId":stream["id"]}))["state"].clone();
        }Ok(())
    }).await
}
pub async fn poll_stream(app: App) {
    loop {
        if let Ok(_gate) = app.auth.operation.try_lock()
            && let Err(e) = refresh_stream(&app).await
        {
            eprintln!("Stream status: {e}");
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
