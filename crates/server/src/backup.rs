//! Section-selective backup interchange, including the twelve user-editable mask images.
use crate::{App, Model, error, now, response, store, transaction};
use axum::{
    body::to_bytes,
    extract::{Query, Request, State},
    http::{StatusCode, header},
    response::Response,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, io, path::Path, sync::Arc};
const CONFIG: [&str; 9] = [
    "ui",
    "deployment",
    "twitch",
    "broadcast",
    "dota",
    "updates",
    "protection",
    "predictions",
    "spectatorPredictions",
];
fn names() -> impl Iterator<Item = String> {
    ["draft-screenshot.png", "queue-screenshot.png"]
        .into_iter()
        .map(String::from)
        .chain((0..10).map(|i| format!("topbar-slot-{i}.png")))
}
fn selected(keys: &[String], name: &str) -> bool {
    keys.iter().any(|k| k == name || k == "all")
}
fn export_images(dir: &Path) -> io::Result<Value> {
    let mut files = json!({});
    for name in names() {
        match fs::read(dir.join(&name)) {
            Ok(bytes) => files[name] = json!(STANDARD.encode(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    Ok(json!({"files":files}))
}
pub async fn export(
    State(app): State<App>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let keys = query
        .get("sections")
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("all")
        .split(',')
        .map(|s| s.trim().to_owned())
        .collect::<Vec<_>>();
    let _gate = app.assets.lock().await;
    let model = app.model.lock().await;
    let mut sections = json!({});
    for key in CONFIG {
        if selected(&keys, key) {
            sections[key] = model.config[key].clone();
        }
    }
    if selected(&keys, "streamerStats") {
        sections["streamerStats"] = model.state["streamerStats"].clone();
    }
    let assets = model.dir.join("assets");
    drop(model);
    if selected(&keys, "customAssets") {
        match tokio::task::spawn_blocking(move || export_images(&assets)).await {
            Ok(Ok(v)) => sections["customAssets"] = v,
            _ => {
                return error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not read backup assets",
                );
            }
        }
    }
    let stamp = now();
    let mut res = response(
        json!({"app":"DotaStreamKit","formatVersion":1,"exportedAt":stamp,"version":env!("CARGO_PKG_VERSION"),"sections":sections}),
    );
    if let Ok(value) = header::HeaderValue::from_str(&format!(
        "attachment; filename=\"DotaStreamKit-backup-{}.json\"",
        stamp.replace([':', '.'], "-")
    )) {
        res.headers_mut().insert(header::CONTENT_DISPOSITION, value);
    }
    res
}
fn apply(
    model: &mut Model,
    source: &Value,
    keys: &[String],
    writes: &mut transaction::Writes,
) -> io::Result<Vec<&'static str>> {
    let defaults: Value = serde_json::from_str(include_str!("../../../src/default-config.json"))?;
    let mut imported = vec![];
    for key in CONFIG {
        if selected(keys, key)
            && let Some(value) = source.get(key)
        {
            let reset = matches!(key, "protection" | "predictions" | "spectatorPredictions");
            let mut next = if reset {
                defaults[key].clone()
            } else {
                model.config[key].clone()
            };
            store::merge(&mut next, value);
            if key == "dota" && !crate::model::valid_token(&next["gsiToken"]) {
                next["gsiToken"] = model.config[key]["gsiToken"].clone();
            }
            model.config[key] = next;
            imported.push(key);
        }
    }
    crate::model::normalize_config(&mut model.config, &defaults);
    crate::twitch_auth::hydrate(model);
    if model.config["broadcast"]["highlights"] != true {
        model.highlight_tracker = Default::default();
    }
    if selected(keys, "streamerStats")
        && let Some(stats) = source.get("streamerStats")
    {
        model.state["streamerStats"] = dota_game_core::stats::normalize(stats);
        imported.push("streamerStats");
    }
    if selected(keys, "customAssets")
        && let Some(assets) = source.get("customAssets")
    {
        for name in names() {
            if let Some(encoded) = assets["files"][&name].as_str() {
                let bytes = STANDARD
                    .decode(encoded)
                    .map_err(|_| io::Error::other("Invalid image encoding"))?;
                if bytes.len() > 30 * 1024 * 1024 {
                    return Err(io::Error::other("Image is too large"));
                }
                writes.push((format!("assets/{name}"), bytes));
            }
        }
        imported.push("customAssets");
    }
    model.masks();
    Ok(imported)
}
pub async fn import(State(app): State<App>, req: Request) -> Response {
    let Ok(bytes) = to_bytes(req.into_body(), 100 * 1024 * 1024).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "Backup is too large");
    };
    let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
        return error(StatusCode::BAD_REQUEST, "Invalid backup file");
    };
    let file = body.get("backup").unwrap_or(&body);
    let source = file
        .get("sections")
        .filter(|v| v.is_object())
        .unwrap_or(file);
    if !source.is_object() {
        return error(StatusCode::BAD_REQUEST, "Invalid backup file");
    }
    let keys = body["sections"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(|| vec!["all".into()]);
    let _auth = if selected(&keys, "twitch") {
        match app.auth.operation.try_lock() {
            Ok(g) => Some(g),
            Err(_) => {
                return error(
                    StatusCode::CONFLICT,
                    "Another Twitch operation is in progress",
                );
            }
        }
    } else {
        None
    };
    let resolved = if _auth.is_some() {
        match crate::twitch_routes::resolve_change(&app, &source["twitch"]).await {
            Ok(user) => user,
            Err(e) => return error(e.0, &e.1),
        }
    } else {
        None
    };
    let _gate = app.assets.lock().await;
    let mut model = app.model.lock().await;
    let mut candidate = model.clone();
    let mut writes = vec![];
    let imported = match apply(&mut candidate, source, &keys, &mut writes) {
        Ok(v) => v,
        Err(e) => return error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    if let Err(e) = candidate.guard_twitch_changes(&model) {
        return error(StatusCode::CONFLICT, &e.to_string());
    }
    if let Some(user) = resolved {
        crate::twitch_routes::apply_user(&mut candidate, &user);
    }
    let restart = candidate.config["deployment"]["mode"] != model.config["deployment"]["mode"];
    if let Err(e) = candidate.persist(&model, writes) {
        eprintln!("Import failed: {e}");
        return error(StatusCode::INTERNAL_SERVER_ERROR, "Could not save backup");
    }
    if imported.contains(&"dota")
        && let Err(e) = crate::dota::refresh_installed(&candidate.config, app.port)
    {
        eprintln!("Could not refresh installed Dota GSI config: {e}");
    }
    let snapshot = candidate.snapshot();
    *model = candidate;
    app.events.send_replace(Arc::from(snapshot.to_string()));
    response(json!({"ok":true,"imported":imported,"restartRequired":restart,"state":snapshot}))
}
