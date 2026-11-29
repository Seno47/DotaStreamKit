//! HTTP and server-sent events used by the local dashboard.
use js_sys::{Function, JSON, Object, Reflect};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;
use web_sys::{EventSource, MessageEvent, RequestInit, Response};

#[wasm_bindgen]
pub fn subscribe(receive: Function) -> Result<EventSource, JsValue> {
    let source = EventSource::new("/api/events")?;
    let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |message: MessageEvent| {
        if let Some(raw) = message.data().as_string()
            && let Ok(snapshot) = JSON::parse(&raw)
            && let Err(e) = receive.call1(&JsValue::NULL, &snapshot)
        {
            web_sys::console::error_1(&e);
        }
    });
    source.set_onmessage(Some(on_message.into_js_value().unchecked_ref()));
    Ok(source)
}
#[wasm_bindgen]
pub async fn request(path: &str, body: JsValue, method: &str) -> Result<JsValue, JsValue> {
    let init = RequestInit::new();
    init.set_method(method);
    if !body.is_null() && !body.is_undefined() {
        let headers = web_sys::Headers::new()?;
        headers.set("content-type", "application/json")?;
        init.set_headers_headers(&headers);
        init.set_body(JSON::stringify(&body)?.as_ref());
    }
    let response: Response = JsFuture::from(
        web_sys::window()
            .unwrap()
            .fetch_with_str_and_init(path, &init),
    )
    .await?
    .dyn_into()?;
    let value = JsFuture::from(response.json()?)
        .await
        .unwrap_or_else(|_| Object::new().into());
    if !response.ok() {
        let detail = Reflect::get(&value, &JsValue::from_str("error"))
            .ok()
            .and_then(|v| v.as_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("HTTP {}", response.status()));
        return Err(js_sys::Error::new(&detail).into());
    }
    Ok(value)
}
