//! Import/export and user-supplied overlay screenshots in the dashboard.
use crate::{
    browser::{doc, elements},
    catalog::translate,
    network::request,
};
use base64::Engine;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, File, HtmlAnchorElement, HtmlInputElement, Url};
thread_local! {static CHECKED:Cell<f64>=const{Cell::new(0.)};static LAST:RefCell<Value>=const{RefCell::new(Value::Null)};}
fn lang() -> String {
    doc()
        .document_element()
        .and_then(|e| e.get_attribute("lang"))
        .unwrap_or_else(|| "ru".into())
}
fn t(key: &str) -> String {
    translate(&lang(), key).into()
}
fn inputs() -> Vec<HtmlInputElement> {
    doc()
        .query_selector_all("#backupSections [data-backup-section]")
        .map(elements)
        .into_iter()
        .flatten()
        .filter_map(|e| e.dyn_into().ok())
        .collect()
}
#[wasm_bindgen]
pub fn backup_checks(all: bool) {
    let Some(master) = doc()
        .get_element_by_id("backupAll")
        .and_then(|el| el.dyn_into::<HtmlInputElement>().ok())
    else {
        return;
    };
    let inputs = inputs();
    if all {
        for i in inputs {
            i.set_checked(master.checked());
        }
    } else {
        master.set_checked(inputs.iter().all(|i| i.checked()));
    }
}
fn sections() -> Vec<String> {
    inputs()
        .into_iter()
        .filter(|i| i.checked())
        .filter_map(|i| i.get_attribute("data-backup-section"))
        .collect()
}
fn alert(text: &str) {
    let _ = web_sys::window().unwrap().alert_with_message(text);
}
fn status(key: &str) -> Result<(), JsValue> {
    if let Some(el) = doc().get_element_by_id("backupStatus") {
        el.set_attribute("data-custom", "true")?;
        el.set_text_content(Some(&t(key)));
    }
    Ok(())
}
#[wasm_bindgen]
pub async fn export_backup() -> Result<(), JsValue> {
    let sections = sections();
    if sections.is_empty() {
        alert(&t("backupHelp"));
        return Ok(());
    }
    let url = format!(
        "/api/backup/export?sections={}",
        String::from(js_sys::encode_uri_component(&sections.join(",")))
    );
    let reply = JsFuture::from(web_sys::window().unwrap().fetch_with_str(&url))
        .await?
        .dyn_into::<web_sys::Response>()?;
    if !reply.ok() {
        let data = JsFuture::from(reply.json()?).await.ok();
        let detail = data
            .and_then(|v| js_sys::Reflect::get(&v, &"error".into()).ok()?.as_string())
            .unwrap_or_else(|| format!("HTTP {}", reply.status()));
        return Err(js_sys::Error::new(&detail).into());
    }
    let blob = JsFuture::from(reply.blob()?).await?.dyn_into::<Blob>()?;
    let url = Url::create_object_url_with_blob(&blob)?;
    let download = doc().create_element("a")?.dyn_into::<HtmlAnchorElement>()?;
    download.set_href(&url);
    let iso = String::from(js_sys::Date::new_0().to_iso_string());
    download.set_download(&format!("DotaStreamKit-backup-{}.json", &iso[..10]));
    doc()
        .body()
        .ok_or("Missing document body")?
        .append_child(&download)?;
    download.click();
    download.remove();
    Url::revoke_object_url(&url)?;
    status("backupExported")
}
#[wasm_bindgen]
pub async fn import_backup() -> Result<(), JsValue> {
    let input = doc()
        .get_element_by_id("importBackupFile")
        .ok_or("Missing backup upload")?
        .dyn_into::<HtmlInputElement>()?;
    let Some(file) = input.files().and_then(|f| f.get(0)) else {
        return Ok(());
    };
    let raw = JsFuture::from(file.text())
        .await?
        .as_string()
        .ok_or("Invalid backup")?;
    let backup = js_sys::JSON::parse(&raw)?;
    let sections = sections();
    if sections.is_empty() {
        alert(&t("backupHelp"));
        return Ok(());
    }
    let body = js_sys::Object::new();
    js_sys::Reflect::set(&body, &"backup".into(), &backup)?;
    js_sys::Reflect::set(
        &body,
        &"sections".into(),
        &js_sys::JSON::parse(&json!(sections).to_string())?,
    )?;
    let reply = request("/api/backup/import", body.into(), "POST").await?;
    input.set_value("");
    status("backupImported")?;
    if js_sys::Reflect::get(&reply, &"restartRequired".into())?.as_bool() == Some(true) {
        alert(&t("deploymentRestartRequired"));
    }
    Ok(())
}
fn render_assets(data: &Value) {
    if data.is_null() {
        return;
    }
    let slots = (0..10)
        .map(|i| &data[format!("topbar-slot-{i}.png")])
        .filter(|v| v["exists"] == true)
        .collect::<Vec<_>>();
    let kilobytes = |a: &Value| (a["bytes"].as_f64().unwrap_or(0.) / 1024.).round();
    let size = |key: &str| {
        let a = &data[key];
        if a["exists"] != true {
            t("notAvailable")
        } else {
            format!(
                "{} KB",
                a["kilobytes"]
                    .as_f64()
                    .filter(|n| *n != 0.)
                    .unwrap_or_else(|| kilobytes(a))
            )
        }
    };
    let bytes = slots
        .iter()
        .filter_map(|a| a["bytes"].as_f64())
        .fold(0.0, |total, bytes| total + bytes);
    let line = format!(
        "{}: {}/10, {} KB | {}: {} | {}: {} | {}: {}",
        t("assetSlots"),
        slots.len(),
        (bytes / 1024.).round(),
        t("assetDraft"),
        size("draft-screenshot.png"),
        t("assetQueue"),
        size("queue-screenshot.png"),
        t("assetMinimap"),
        size("fake-minimap-vision-realistic.png")
    );
    if let Some(el) = doc().get_element_by_id("assetStatus") {
        el.set_text_content(Some(&line));
    }
}
#[wasm_bindgen]
pub async fn refresh_assets(force: bool) {
    let now = js_sys::Date::now();
    if !force && CHECKED.with(|c| now - c.get() < 2000.) {
        LAST.with_borrow(render_assets);
        return;
    }
    CHECKED.with(|c| c.set(now));
    let Ok(data) = request("/api/assets", JsValue::NULL, "GET").await else {
        return;
    };
    if let Ok(raw) = js_sys::JSON::stringify(&data)
        && let Ok(data) = serde_json::from_str::<Value>(&String::from(raw))
    {
        render_assets(&data);
        LAST.replace(data);
    }
}
#[wasm_bindgen]
pub async fn upload_asset(name: &str, file: Option<File>) -> Result<(), JsValue> {
    let Some(file) = file else { return Ok(()) };
    let mime = file.type_();
    if !matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/webp") {
        return Err(js_sys::Error::new(&t("neededImage")).into());
    }
    let bytes = JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| js_sys::Error::new(&t("readFileFailed")))?;
    let encoded =
        base64::engine::general_purpose::STANDARD.encode(js_sys::Uint8Array::new(&bytes).to_vec());
    let payload = json!({"name":name,"dataUrl":format!("data:{mime};base64,{encoded}")});
    request(
        "/api/assets",
        js_sys::JSON::parse(&payload.to_string())?,
        "POST",
    )
    .await?;
    refresh_assets(true).await;
    Ok(())
}
