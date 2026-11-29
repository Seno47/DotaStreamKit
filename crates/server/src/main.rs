//! Native Dota HTTP server. Configuration and authenticated GSI share the existing disk and wire formats.
#![forbid(unsafe_code)]
mod assets;
mod backup;
mod dota;
mod highlights;
mod match_history;
mod match_result;
mod menu_ocr;
mod model;
mod paths;
#[cfg(windows)]
mod picker;
mod prediction_worker;
mod publications;
mod ranks;
mod screen;
mod security;
mod store;
mod transaction;
mod twitch_auth;
mod twitch_http;
mod twitch_predictions;
mod twitch_routes;
#[cfg(test)]
mod twitch_tests;
mod updates;

use axum::{
    Json, Router,
    body::to_bytes,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware,
    response::{
        IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{get, post},
};
use model::Model;
use security::{Policy, error};
use serde_json::{Value, json};
use std::{
    convert::Infallible,
    env, io,
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::Arc,
};
use subtle::ConstantTimeEq;
use tokio::sync::{Mutex, watch};
use tokio_stream::{StreamExt, wrappers::WatchStream};
use tower::ServiceExt;
use tower_http::services::ServeDir;
use url::Url;

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
#[derive(Clone)]
struct App {
    port: u16,
    assets: Arc<Mutex<()>>,
    picker: Arc<Mutex<()>>,
    rank_work: Arc<tokio::sync::Notify>,
    prediction_work: Arc<tokio::sync::Notify>,
    auth: Arc<twitch_auth::Auth>,
    updates: Arc<updates::Updates>,
    model: Arc<Mutex<Model>>,
    events: watch::Sender<Arc<str>>,
    public: PathBuf,
}
impl App {
    async fn change<T>(
        &self,
        apply: impl FnOnce(&mut Model) -> twitch_http::Result<T>,
    ) -> twitch_http::Result<T> {
        let mut model = self.model.lock().await;
        let mut next = model.clone();
        let result = apply(&mut next)?;
        next.persist(&model, vec![])?;
        *model = next;
        self.events
            .send_replace(Arc::from(model.snapshot().to_string()));
        Ok(result)
    }
}
fn response(v: Value) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(v)).into_response()
}
async fn state(State(app): State<App>) -> Response {
    let snapshot = app.events.borrow().clone();
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
        ],
        snapshot.to_string(),
    )
        .into_response()
}
async fn config(State(app): State<App>) -> Response {
    response(app.model.lock().await.snapshot()["config"].take())
}
async fn events(State(app): State<App>) -> Response {
    let stream = WatchStream::new(app.events.subscribe())
        .map(|s| Ok::<_, Infallible>(Event::default().data(s.as_ref())));
    Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response()
}
async fn static_file(State(app): State<App>, req: Request) -> Response {
    let result = ServeDir::new(&app.public).oneshot(req).await;
    let mut res = result
        .unwrap_or_else(|never| match never {})
        .into_response();
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    res
}
async fn asset(State(app): State<App>, req: Request) -> Response {
    let name = req
        .uri()
        .path()
        .strip_prefix("/assets/")
        .unwrap_or("")
        .to_string();
    if !assets::names().contains(&name) {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    let dir = app.model.lock().await.dir.join("assets");
    let root = if dir.join(&name).is_file() {
        dir
    } else {
        app.public.join("default-assets")
    };
    let (mut parts, body) = req.into_parts();
    parts.uri = match format!("/{name}").parse() {
        Ok(uri) => uri,
        Err(_) => return error(StatusCode::NOT_FOUND, "Not found"),
    };
    ServeDir::new(root)
        .oneshot(Request::from_parts(parts, body))
        .await
        .unwrap_or_else(|never| match never {})
        .into_response()
}
async fn detect_dota(State(app): State<App>) -> Response {
    let target = tokio::task::spawn_blocking(dota::detect)
        .await
        .ok()
        .flatten();
    let Some(target) = target else {
        return error(
            StatusCode::NOT_FOUND,
            "Dota 2 was not found automatically. Set the Dota 2 folder manually.",
        );
    };
    let mut model = app.model.lock().await;
    let mut cfg = model.config.clone();
    target.bind(&mut cfg);
    if let Err(e) = store::save(&model.dir.join("config.json"), &cfg) {
        return error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
    }
    model.config = cfg;
    app.events
        .send_replace(Arc::from(model.snapshot().to_string()));
    let mut found = target.describe();
    found["ok"] = json!(true);
    response(found)
}
async fn presence(app: App) {
    loop {
        let running = tokio::task::spawn_blocking(dota::running)
            .await
            .unwrap_or(false);
        {
            let mut model = app.model.lock().await;
            let changed = model.presence(running);
            if changed {
                app.events
                    .send_replace(Arc::from(model.snapshot().to_string()));
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
}
async fn asset_status(State(app): State<App>) -> Response {
    let dir = app.model.lock().await.dir.join("assets");
    response(assets::status(&dir))
}
async fn upload_asset(State(app): State<App>, req: Request) -> Response {
    let bytes = match to_bytes(req.into_body(), 42 * 1024 * 1024).await {
        Ok(v) => v,
        Err(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, "Request body is too large"),
    };
    let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
        return error(StatusCode::BAD_REQUEST, "Invalid JSON body");
    };
    let _gate = app.assets.lock().await;
    let dir = app.model.lock().await.dir.join("assets");
    let result = tokio::task::spawn_blocking(move || {
        let config: Value = serde_json::from_str(include_str!("../../../src/default-config.json"))?;
        assets::upload(
            &dir,
            body["name"].as_str().unwrap_or(""),
            body["dataUrl"].as_str().unwrap_or(""),
            &config,
        )?;
        Ok::<_, io::Error>(assets::status(&dir))
    })
    .await;
    match result {
        Ok(Ok(v)) => response(v),
        Ok(Err(e)) => error(StatusCode::BAD_REQUEST, &e.to_string()),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Image processing failed"),
    }
}
fn region(v: &Value) -> Option<Value> {
    let mut obj = json!({});
    for (key, min, max) in [
        ("x", -10000, 10000),
        ("y", -10000, 10000),
        ("width", 10, 2000),
        ("height", 10, 2000),
    ] {
        let value = &v[key];
        let n = value
            .as_f64()
            .or_else(|| value.as_str()?.trim().parse().ok())?
            .trunc();
        if !n.is_finite() || n < f64::from(min) || n > f64::from(max) {
            return None;
        }
        obj[key] = json!(n as i64);
    }
    Some(obj)
}
async fn mutate(State(app): State<App>, req: Request) -> Response {
    let route = req.uri().path().to_owned();
    let bytes = match to_bytes(req.into_body(), 2 * 1024 * 1024).await {
        Ok(v) => v,
        Err(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, "Request body is too large"),
    };
    let body: Value = if bytes.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => return error(StatusCode::BAD_REQUEST, "Invalid JSON body"),
        }
    };
    let _auth = if route == "/api/config" && body.get("twitch").is_some() {
        match app.auth.operation.try_lock() {
            Ok(g) => Some(g),
            Err(_) => return twitch_auth::Auth::busy().into_response(),
        }
    } else {
        None
    };
    let resolved = if _auth.is_some() {
        match twitch_routes::resolve_change(&app, &body["twitch"]).await {
            Ok(user) => user,
            Err(e) => return e.into_response(),
        }
    } else {
        None
    };
    let mut model = app.model.lock().await;
    let mut next = model.clone();
    let mut reply = None;
    match route.as_str() {
        "/api/install-gsi" => {
            let manual = ["dotaPath", "cfgDir"]
                .iter()
                .find_map(|k| body[k].as_str().filter(|s| !s.is_empty()))
                .or_else(|| {
                    ["installPath", "cfgDir"]
                        .iter()
                        .find_map(|k| next.config["dota"][k].as_str().filter(|s| !s.is_empty()))
                })
                .unwrap_or("");
            let Some(target) = dota::manual(manual).or_else(dota::detect) else {
                return error(
                    StatusCode::BAD_REQUEST,
                    "Dota 2 was not found. Set the Dota 2 folder manually.",
                );
            };
            let file = match target.install(
                next.config["dota"]["gsiToken"].as_str().unwrap_or(""),
                app.port,
            ) {
                Ok(p) => p,
                Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
            };
            target.bind(&mut next.config);
            let mut found = target.describe();
            found["ok"] = json!(true);
            found["cfgPath"] = json!(file);
            next.event(
                "system",
                format!("Dota GSI config installed: {}", file.display()),
            );
            reply = Some(found);
        }
        "/gsi/dota2" => {
            let actual = body["auth"]["token"].as_str().unwrap_or("");
            let expected = model.config["dota"]["gsiToken"].as_str().unwrap_or("");
            if expected.is_empty() || !bool::from(actual.as_bytes().ct_eq(expected.as_bytes())) {
                return error(
                    StatusCode::FORBIDDEN,
                    "Invalid Dota GSI token; reinstall the GSI config from Setup",
                );
            }
            next.ingest(&body);
            reply = Some(json!({"ok":true}));
        }
        "/api/config" => next.update_config(&body),
        "/api/protection" => next.update_protection(&body),
        "/api/streamer-stats/reset"
        | "/api/streamer-stats/restore"
        | "/api/streamer-stats/goal-reset" => {
            let stats = &next.state["streamerStats"];
            let updated = match route.as_str() {
                "/api/streamer-stats/reset" => dota_game_core::stats::reset(stats, &now()),
                "/api/streamer-stats/restore" => dota_game_core::stats::restore(stats, &now()),
                _ => dota_game_core::stats::reset_goal(stats, &body["accountId"]),
            };
            next.state["streamerStats"] = updated["state"].clone();
        }
        "/api/menu-mmr-ocr/set-region" => {
            let Some(v) = region(&body) else {
                return error(StatusCode::BAD_REQUEST, "Invalid screen region");
            };
            next.config["protection"]["matchIntel"]["menuMmrOcrRegion"] = v.clone();
            reply = Some(json!({"region":v}));
        }
        "/api/menu-mmr-ocr/clear-region" => {
            next.config["protection"]["matchIntel"]["menuMmrOcrRegion"] = Value::Null;
            reply = Some(json!({"ok":true}));
        }
        _ => return error(StatusCode::NOT_FOUND, "Not found"),
    }
    if route == "/api/config"
        && let Err(e) = next.guard_twitch_changes(&model)
    {
        return error(StatusCode::CONFLICT, &e.to_string());
    }
    if let Some(user) = resolved {
        twitch_routes::apply_user(&mut next, &user);
    }
    if let Err(e) = next.persist(&model, vec![]) {
        eprintln!("Storage error: {e}");
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not persist changes",
        );
    }
    let snapshot = next.snapshot();
    *model = next;
    app.events.send_replace(Arc::from(snapshot.to_string()));
    if matches!(
        route.as_str(),
        "/gsi/dota2" | "/api/protection" | "/api/config"
    ) {
        app.rank_work.notify_one();
        app.prediction_work.notify_one();
    }
    response(reply.unwrap_or(snapshot))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut preview = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            #[cfg(windows)]
            "--pick-region" => {
                let result = picker::run()?;
                println!("{}", result.unwrap_or_else(|| json!({"cancelled":true})));
                return Ok(());
            }
            "--preview" => preview = true,
            "-V" | "--version" => {
                println!("DotaStreamKit {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-h" | "--help" => {
                println!(
                    "DotaStreamKit [--preview]\nPORT and DOTASTREAMKIT_DATA_DIR override the listener port and data directory."
                );
                return Ok(());
            }
            _ => return Err(format!("Unknown argument {arg}").into()),
        }
    }
    let port = env::var("PORT")
        .ok()
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(if preview { 37274u16 } else { 37273u16 });
    let app_root = paths::root()?;
    let dir = paths::data(&app_root, preview);
    let _guard =
        store::Instance::acquire(&dir, port).map_err(|e| io::Error::other(e.to_string()))?;
    transaction::recover(&dir)?;
    if !preview
        && env::var("DOTASTREAMKIT_LAUNCHER").as_deref() == Ok("1")
        && env::var("DOTASTREAMKIT_SKIP_LEGACY_DATA").as_deref() != Ok("1")
    {
        paths::import_previous(&app_root, &dir)?;
    }
    let password = env::var("DOTASTREAMKIT_SERVER_PASSWORD").unwrap_or_default();
    let model = Model::load(&dir, port, !password.is_empty())?;
    if let Err(e) = dota::refresh_installed(&model.config, port) {
        eprintln!("Could not refresh installed Dota GSI config: {e}");
    }
    let addr = if model.network {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    };
    let origin = model.config["deployment"]["publicBaseUrl"]
        .as_str()
        .and_then(|s| Url::parse(s).ok())
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_default();
    let policy = Policy {
        remote: model.network,
        password,
        origin,
    };
    let (feed, _) = watch::channel(Arc::from(model.snapshot().to_string()));
    let public = app_root.join("public");
    if !Path::new(&public).join("index.html").is_file() {
        return Err("Missing public/index.html in application root".into());
    }
    assets::prepare(
        &dir.join("assets"),
        &public.join("default-assets"),
        &serde_json::from_str(include_str!("../../../src/default-config.json"))?,
    )?;
    let app = App {
        port,
        assets: Arc::new(Mutex::new(())),
        picker: Arc::new(Mutex::new(())),
        rank_work: Arc::new(tokio::sync::Notify::new()),
        prediction_work: Arc::new(tokio::sync::Notify::new()),
        auth: Arc::new(twitch_auth::Auth::new(twitch_http::Twitch::new()?)),
        updates: Arc::new(updates::Updates::new()?),
        model: Arc::new(Mutex::new(model)),
        events: feed,
        public,
    };
    tokio::spawn(menu_ocr::run(app.clone()));
    tokio::spawn(updates::startup(app.clone()));
    tokio::spawn(ranks::run(app.clone()));
    tokio::spawn(match_history::run(app.clone()));
    tokio::spawn(prediction_worker::run(app.clone()));
    tokio::spawn(publications::run(app.clone()));
    tokio::spawn(presence(app.clone()));
    tokio::spawn(twitch_routes::poll_stream(app.clone()));
    let mut router = Router::new()
        .route("/auth/twitch", get(twitch_auth::start))
        .route("/auth/twitch/callback", get(twitch_auth::callback))
        .route("/api/twitch/logout", post(twitch_auth::logout))
        .route("/api/twitch/chat", post(twitch_routes::chat))
        .route("/api/twitch/resolve-channel", post(twitch_routes::resolve))
        .route(
            "/api/twitch/predictions",
            get(twitch_routes::predictions).post(twitch_predictions::create),
        )
        .route(
            "/api/twitch/predictions/active/refresh",
            post(twitch_predictions::refresh),
        )
        .route(
            "/api/twitch/predictions/{id}/{action}",
            post(twitch_predictions::end),
        )
        .route("/api/menu-mmr-ocr/pick-region", post(screen::picker))
        .route("/api/updates/check", get(updates::check_api))
        .route("/api/updates/install", post(updates::install))
        .route("/api/backup/export", get(backup::export))
        .route("/api/backup/import", post(backup::import))
        .route("/api/dota/detect", get(detect_dota))
        .route("/api/install-gsi", post(mutate))
        .route("/api/state", get(state))
        .route("/api/assets", get(asset_status).post(upload_asset))
        .route("/api/events", get(events))
        .route("/api/config", get(config).post(mutate))
        .route("/assets/{name}", get(asset));
    for path in [
        "/gsi/dota2",
        "/api/protection",
        "/api/streamer-stats/reset",
        "/api/streamer-stats/restore",
        "/api/streamer-stats/goal-reset",
        "/api/menu-mmr-ocr/set-region",
        "/api/menu-mmr-ocr/clear-region",
    ] {
        router = router.route(path, post(mutate));
    }
    let listener = tokio::net::TcpListener::bind((addr, port)).await?;
    app.change(|m| {
        m.event(
            "system",
            format!("DotaStreamKit started on http://localhost:{port}"),
        );
        Ok(())
    })
    .await?;
    let routes = router
        .fallback(get(static_file))
        .with_state(app)
        .layer(middleware::from_fn_with_state(policy, security::enforce));
    println!("DotaStreamKit listening on {}", listener.local_addr()?);
    axum::serve(
        listener,
        routes.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}
