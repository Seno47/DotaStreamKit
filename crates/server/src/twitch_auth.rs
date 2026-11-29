//! Single-use authorization codes, token validation, renewal and public session status.
use crate::{
    App, Model, response,
    twitch_http::{Failure, Result, Twitch},
};
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{TimeZone, Utc};
use reqwest::Method;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;
use url::Url;

pub const SCOPES: [&str; 2] = ["channel:manage:predictions", "user:write:chat"];
pub const MARKER_SCOPE: &str = "channel:manage:broadcast";
fn requested_scopes(m: &Model) -> Vec<&'static str> {
    let mut scopes = SCOPES.to_vec();
    let config = &m.config["broadcast"];
    if config["highlights"] == true && config["twitchMarkers"] == true {
        scopes.push(MARKER_SCOPE);
    }
    scopes
}
const TTL: Duration = Duration::from_secs(10 * 60);
pub struct Auth {
    pub http: Twitch,
    pub operation: Mutex<()>,
    states: Mutex<HashMap<String, (Instant, String, String)>>,
}
impl Auth {
    pub fn new(http: Twitch) -> Self {
        Self {
            http,
            operation: Mutex::new(()),
            states: Mutex::new(HashMap::new()),
        }
    }
    pub fn busy() -> Failure {
        Failure::conflict("Another Twitch operation is in progress")
    }
}
pub fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}
fn nullable(s: &str) -> Value {
    json!((!s.is_empty()).then_some(s))
}
pub fn redirect_uri(m: &Model) -> String {
    let base = s(&m.config["deployment"], "publicBaseUrl");
    if m.network && !base.is_empty() {
        format!("{base}/auth/twitch/callback")
    } else {
        let uri = s(&m.config["twitch"], "redirectUri");
        if uri.is_empty() {
            format!("http://localhost:{}/auth/twitch/callback", m.port)
        } else {
            uri.into()
        }
    }
}
pub fn target(m: &Model) -> (&str, &str) {
    let c = &m.config["twitch"];
    if c["channelMode"] == "separate" {
        let login = s(c, "targetBroadcasterLogin");
        (
            s(c, "targetBroadcasterId"),
            if login.is_empty() {
                s(c, "targetChannelLogin")
            } else {
                login
            },
        )
    } else {
        (
            s(&m.token, "broadcasterId"),
            s(&m.token, "broadcasterLogin"),
        )
    }
}
fn scopes(v: &Value) -> Vec<String> {
    if let Some(a) = v.as_array() {
        a.iter()
            .filter_map(|i| i.as_str().filter(|s| !s.is_empty()).map(String::from))
            .collect()
    } else {
        v.as_str()
            .unwrap_or("")
            .split_whitespace()
            .map(String::from)
            .collect()
    }
}
pub fn hydrate(m: &mut Model) {
    let c = &m.config["twitch"];
    let t = &m.token;
    let authenticated = !s(t, "accessToken").is_empty();
    let granted = scopes(&t["scopes"]);
    let missing = requested_scopes(m)
        .into_iter()
        .filter(|scope| authenticated && !granted.iter().any(|s| s == scope))
        .collect::<Vec<_>>();
    let (id, name) = target(m);
    let stream = &m.stream;
    let live = if authenticated && !id.is_empty() && stream["broadcasterId"] == id {
        stream
    } else {
        &Value::Null
    };
    let saved = s(c, "targetBroadcasterLogin");
    let mut status = json!({"authenticated":authenticated,"broadcasterId":nullable(s(t,"broadcasterId")),"broadcasterLogin":nullable(s(t,"broadcasterLogin")),"channelMode":c["channelMode"],"targetBroadcasterId":nullable(s(c,"targetBroadcasterId")),"targetBroadcasterLogin":nullable(if saved.is_empty(){s(c,"targetChannelLogin")}else{saved}),"effectiveBroadcasterId":nullable(id),"effectiveBroadcasterLogin":nullable(name),"targetMatchesToken":if id.is_empty()||s(t,"broadcasterId").is_empty(){Value::Null}else{json!(t["broadcasterId"]==id)},"effectiveRedirectUri":redirect_uri(m),"tokenExpiresAt":t["expiresAt"],"scopes":granted,"missingScopes":missing,"needsReconnect":!missing.is_empty()||m.auth_error.is_some(),"isLive":live["isLive"],"streamId":live["streamId"],"streamGameName":live["gameName"],"streamTitle":live["title"],"streamCheckedAt":live["checkedAt"]});
    if let Some(e) = &m.auth_error {
        status["authError"] = json!(e);
    }
    m.state["twitch"] = status;
}
fn redirect_to(url: &str) -> Response {
    (StatusCode::FOUND, [(axum::http::header::LOCATION, url)]).into_response()
}
pub async fn start(
    State(app): State<App>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response> {
    let m = app.model.lock().await;
    let c = &m.config["twitch"];
    let client = s(c, "clientId").to_owned();
    let redirect = redirect_uri(&m);
    if client.is_empty() || s(c, "clientSecret").is_empty() {
        return Err(Failure::bad(
            "Set Twitch Client ID and Client Secret in the local dashboard first.",
        ));
    }
    let force = q.get("force").is_some_and(|s| s == "1");
    if !force
        && m.state["twitch"]["authenticated"] == true
        && m.state["twitch"]["needsReconnect"] != true
        && m.state["twitch"]["targetMatchesToken"] != false
    {
        return Ok(redirect_to("/?twitch=connected"));
    }
    let scopes = requested_scopes(&m);
    drop(m);
    let mut buf = [0u8; 16];
    getrandom::fill(&mut buf).map_err(|_| {
        Failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Random generator unavailable".into(),
        )
    })?;
    let csrf = buf.iter().map(|v| format!("{v:02x}")).collect::<String>();
    let mut states = app.auth.states.lock().await;
    states.retain(|_, v| v.0.elapsed() < TTL);
    if states.len() >= 256 {
        return Err(Failure(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many pending sign-ins".into(),
        ));
    }
    states.insert(
        csrf.clone(),
        (Instant::now(), client.clone(), redirect.clone()),
    );
    let mut url =
        Url::parse(&format!("{}/authorize", app.auth.http.identity)).expect("fixed OAuth endpoint");
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("client_id", &client)
            .append_pair("redirect_uri", &redirect)
            .append_pair("response_type", "code")
            .append_pair("scope", &scopes.join(" "))
            .append_pair("state", &csrf);
        if force {
            q.append_pair("force_verify", "true");
        }
    }
    Ok(redirect_to(url.as_str()))
}
pub async fn callback(
    State(app): State<App>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response> {
    if let Some(e) = q.get("error_description").or(q.get("error")) {
        return Err(Failure::bad(&format!("Twitch auth error: {e}")));
    }
    let pending = app
        .auth
        .states
        .lock()
        .await
        .remove(q.get("state").map(String::as_str).unwrap_or(""));
    let Some((_, client, redirect)) = pending.filter(|v| v.0.elapsed() < TTL) else {
        return Err(Failure::bad("Invalid or expired OAuth state"));
    };
    let code = q
        .get("code")
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Failure::bad("Missing OAuth code"))?;
    let _guard = app.auth.operation.try_lock().map_err(|_| Auth::busy())?;
    let m = app.model.lock().await;
    if m.config["twitch"]["clientId"] != client || redirect_uri(&m) != redirect {
        return Err(Failure::conflict("Twitch settings changed during sign-in"));
    }
    let secret = s(&m.config["twitch"], "clientSecret").to_owned();
    drop(m);
    let raw = app
        .auth
        .http
        .token(&[
            ("client_id", &client),
            ("client_secret", &secret),
            ("code", code),
            ("grant_type", "authorization_code"),
            ("redirect_uri", &redirect),
        ])
        .await?;
    accept(&app, &raw, &client).await?;
    Ok(redirect_to("/?twitch=connected"))
}
async fn accept(app: &App, raw: &Value, client: &str) -> Result<String> {
    let access = s(raw, "access_token");
    if access.is_empty() {
        return Err(Failure::bad("Twitch returned an empty token"));
    }
    let detail = app.auth.http.validate(access, client).await?;
    let out = access.to_owned();
    app.change(|m|{
        if m.config["twitch"]["clientId"]!=client{return Err(Failure::conflict("Twitch Client ID changed"));}
        let owner=[&m.state["activePredictionMeta"]["broadcasterId"],&m.state["activePredictionRecovery"]["meta"]["broadcasterId"],&m.config["twitch"]["targetBroadcasterId"]].into_iter().find_map(|v|v.as_str().filter(|s|!s.is_empty()));
        if ongoing(m)&&owner.is_some_and(|id|detail["user_id"]!=id){return Err(Failure::conflict("Resolve or cancel the active prediction before switching broadcasters"));}
        let expires=raw["expires_in"].as_i64().or(detail["expires_in"].as_i64()).unwrap_or(0).clamp(0,10*365*24*60*60);
        let mut token=json!({"accessToken":access,"refreshToken":raw["refresh_token"].as_str().or(m.token["refreshToken"].as_str()),"clientId":client,"expiresAt":Utc.timestamp_opt(Utc::now().timestamp()+expires,0).single().map(|t|t.to_rfc3339()),"broadcasterId":detail["user_id"],"broadcasterLogin":detail["login"]});
        token["scopes"]=json!(scopes(raw.get("scope").unwrap_or(&detail["scopes"])));
        m.token=token;m.validated=Some(Instant::now());m.auth_error=None;
        let c=&mut m.config["twitch"];
        if c["channelMode"]=="personal"||s(c,"targetChannelLogin").eq_ignore_ascii_case(s(&detail,"login")){
            c["targetChannelLogin"]=detail["login"].clone();c["targetBroadcasterLogin"]=detail["login"].clone();c["targetBroadcasterId"]=detail["user_id"].clone();
        }
        hydrate(m);Ok(())
    }).await?;
    Ok(out)
}
pub fn ongoing(m: &Model) -> bool {
    matches!(
        m.state["activePrediction"]["status"].as_str(),
        Some("ACTIVE" | "LOCKED")
    )
}
async fn invalidate(app: &App, e: &Failure) -> Result<()> {
    app.change(|m| {
        m.token = json!({});
        m.stream = Value::Null;
        m.validated = None;
        m.auth_error = Some(e.1.clone());
        hydrate(m);
        Ok(())
    })
    .await
}
async fn access(app: &App, force: bool) -> Result<(String, String)> {
    let m = app.model.lock().await;
    let t = m.token.clone();
    let c = m.config["twitch"].clone();
    let valid = m
        .validated
        .is_some_and(|v| v.elapsed() < Duration::from_secs(3600));
    drop(m);
    let current = s(&t, "accessToken");
    let client = s(&c, "clientId");
    if current.is_empty() {
        return Err(Failure::disconnected());
    }
    let fresh = chrono::DateTime::parse_from_rfc3339(s(&t, "expiresAt"))
        .is_ok_and(|dt| dt.timestamp() > Utc::now().timestamp() + 60);
    if !force && fresh && (t["clientId"].is_null() || t["clientId"] == client) {
        if valid {
            return Ok((client.into(), current.into()));
        }
        match app.auth.http.validate(current, client).await {
            Ok(detail) => {
                app.change(|m| {
                    m.token["broadcasterId"] = detail["user_id"].clone();
                    m.token["broadcasterLogin"] = detail["login"].clone();
                    m.token["scopes"] = json!(scopes(&detail["scopes"]));
                    m.token["clientId"] = json!(client);
                    m.validated = Some(Instant::now());
                    hydrate(m);
                    Ok(())
                })
                .await?;
                return Ok((client.into(), current.into()));
            }
            Err(e) if !e.credential() => return Err(e),
            Err(_) => (),
        }
    }
    let refresh = s(&t, "refreshToken");
    if refresh.is_empty() {
        let e = Failure::disconnected();
        invalidate(app, &e).await?;
        return Err(e);
    }
    let result = app
        .auth
        .http
        .token(&[
            ("client_id", client),
            ("client_secret", s(&c, "clientSecret")),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
        ])
        .await;
    let result = match result {
        Ok(v) => accept(app, &v, client).await,
        Err(e) => Err(e),
    };
    match result {
        Ok(token) => Ok((client.into(), token)),
        Err(e) => {
            if e.credential() {
                invalidate(app, &e).await?;
            }
            Err(e)
        }
    }
}
/// Callers hold the Twitch operation mutex through any state changes following this request.
pub async fn helix(
    app: &App,
    method: Method,
    path: &str,
    params: &[(&str, &str)],
    body: Option<&Value>,
) -> Result<Value> {
    let (client, token) = access(app, false).await?;
    match app
        .auth
        .http
        .helix(method.clone(), path, params, body, &client, &token)
        .await
    {
        Err(e) if e.0 == StatusCode::UNAUTHORIZED => {
            let (client, token) = access(app, true).await?;
            let result = app
                .auth
                .http
                .helix(method, path, params, body, &client, &token)
                .await;
            if let Err(e) = &result
                && e.0 == StatusCode::UNAUTHORIZED
            {
                invalidate(app, e).await?;
            }
            result
        }
        other => other,
    }
}
pub async fn logout(State(app): State<App>, body: Option<Json<Value>>) -> Result<Response> {
    let _guard = app.auth.operation.try_lock().map_err(|_| Auth::busy())?;
    app.change(|m| {
        if ongoing(m) && !body.as_ref().is_some_and(|v| v.0["force"] == true) {
            return Err(Failure::conflict(
                "Resolve or cancel the active prediction before logging out of Twitch",
            ));
        }
        m.event("twitch", "Logged out");
        m.state["delayedChat"] = Value::Null;
        m.token = json!({});
        m.auth_error = None;
        m.stream = Value::Null;
        m.validated = None;
        hydrate(m);
        Ok(())
    })
    .await?;
    Ok(response(app.model.lock().await.snapshot()))
}
