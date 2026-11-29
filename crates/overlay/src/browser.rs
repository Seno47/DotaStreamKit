//! Applies mask updates directly to the OBS DOM while keeping existing elements across GSI frames.
mod flags;
mod goal;
mod intel;
mod prediction;
mod streamer;
use crate::layout::{Rect, Reference, label_box, mask_slot, minimap_source, number};

use serde_json::Value;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Document, EventSource, HtmlElement, MessageEvent};

type Result<T> = std::result::Result<T, JsValue>;
fn required(doc: &Document, id: &str) -> Result<HtmlElement> {
    doc.get_element_by_id(id)
        .and_then(|e| e.dyn_into().ok())
        .ok_or_else(|| JsValue::from_str(id))
}
fn element(doc: &Document, tag: &str, class: &str) -> Result<HtmlElement> {
    let el: HtmlElement = doc.create_element(tag)?.dyn_into()?;
    el.set_class_name(class);
    Ok(el)
}
fn visible(el: &HtmlElement, show: bool) -> Result<()> {
    el.class_list().toggle_with_force("visible", show)?;
    Ok(())
}
fn scaled(el: &HtmlElement, b: Rect, r: Reference, right: bool) -> Result<()> {
    let style = el.style();
    let (x, other_x) = if right {
        ("right", "left")
    } else {
        ("left", "right")
    };
    let (y, other_y) = if b.bottom {
        ("bottom", "top")
    } else {
        ("top", "bottom")
    };
    style.set_property(x, &format!("{}vw", b.left / r.width * 100.0))?;
    style.set_property(other_x, "auto")?;
    style.set_property(y, &format!("{}vh", b.vertical / r.height * 100.0))?;
    style.set_property(other_y, "auto")?;
    style.set_property("width", &format!("{}vw", b.width / r.width * 100.0))?;
    style.set_property("height", &format!("{}vh", b.height / r.height * 100.0))
}
fn uri(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}
fn string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
struct Parts {
    root: HtmlElement,
    class: &'static str,
    nodes: Vec<HtmlElement>,
}
impl Parts {
    fn new(doc: &Document, id: &str, class: &'static str) -> Result<Self> {
        Ok(Self {
            root: required(doc, id)?,
            class,
            nodes: vec![],
        })
    }
    fn resize(&mut self, doc: &Document, count: usize) -> Result<()> {
        while self.nodes.len() > count {
            if let Some(el) = self.nodes.pop() {
                el.remove();
            }
        }
        while self.nodes.len() < count {
            let el = element(doc, "div", self.class)?;
            self.root.append_child(&el)?;
            self.nodes.push(el);
        }
        Ok(())
    }
    fn screenshot(
        &mut self,
        doc: &Document,
        boxes: &[Rect],
        reference: Reference,
        image: &str,
        show: bool,
    ) -> Result<()> {
        self.resize(doc, boxes.len())?;
        for (el, b) in self.nodes.iter().zip(boxes) {
            scaled(el, *b, reference, false)?;
            let style = el.style();
            style.set_property("background-image", image)?;
            style.set_property("background-size", "100vw 100vh")?;
            style.set_property(
                "background-position",
                &format!(
                    "{}vw {}vh",
                    -b.left / reference.width * 100.0,
                    -b.vertical / reference.height * 100.0
                ),
            )?;
            visible(el, show)?;
        }
        Ok(())
    }
}

struct Overlay {
    stats: streamer::Widget,
    goal: streamer::Widget,
    intel: intel::Intel,
    doc: Document,
    queue: Parts,
    draft: Parts,
    slots: Parts,
    minimap: HtmlElement,
    layer: HtmlElement,
    image: HtmlElement,
    label: HtmlElement,
}
impl Overlay {
    fn new(doc: Document) -> Result<Self> {
        let minimap = required(&doc, "minimapMask")?;
        let layer = element(&doc, "div", "minimapMapLayer")?;
        let image = element(&doc, "img", "minimapVisionImage")?;
        image.set_attribute("alt", "")?;
        image.set_attribute("decoding", "async")?;
        image.set_attribute("draggable", "false")?;
        layer.append_child(&image)?;
        minimap.append_child(&layer)?;
        Ok(Self {
            stats: streamer::Widget::new(
                &doc,
                "streamerStats",
                "streamerStats",
                include_str!("browser/stats.html"),
            )?,
            goal: streamer::Widget::new(
                &doc,
                "streamerMmrGoal",
                "streamerMmrGoal",
                include_str!("browser/goal.html"),
            )?,
            intel: intel::Intel::new(&doc)?,
            queue: Parts::new(&doc, "queueMask", "queueMaskPart")?,
            draft: Parts::new(&doc, "draftScreenMask", "draftMaskPart")?,
            slots: Parts::new(&doc, "topBarSlots", "topBarSlot")?,
            label: required(&doc, "spectatorGameLabel")?,
            doc,
            minimap,
            layer,
            image,
        })
    }
    fn render(&mut self, snapshot: &Value) -> Result<()> {
        let config = &snapshot["config"]["protection"];
        let state = &snapshot["state"];
        let visibility = &state["protection"];
        let gsi = &state["gsi"];
        let reference = Reference::new(&config["referenceSize"]);
        let version = uri(state["startedAt"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("1"));
        let draft = visibility["draft"] == true;
        self.queue.screenshot(
            &self.doc,
            &reference.queue(config),
            reference,
            &format!("url('/assets/queue-screenshot.png?v={version}')"),
            visibility["queue"] == true,
        )?;
        let parts: Vec<_> = config["draftMaskParts"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Rect::from_json)
            .collect();
        self.draft.screenshot(
            &self.doc,
            &parts,
            reference,
            &format!("url('/assets/draft-screenshot.png?v={version}')"),
            draft,
        )?;
        let slots = config["topBarSlots"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        self.slots.resize(&self.doc, slots.len())?;
        for (index, (el, data)) in self.slots.nodes.iter().zip(slots).enumerate() {
            scaled(el, Rect::from_json(data), reference, false)?;
            let name = uri(data["asset"].as_str().unwrap_or("undefined"));
            el.style().set_property(
                "background-image",
                &format!("url('/assets/{name}?v={version}')"),
            )?;
            visible(
                el,
                (draft || visibility["topBar"] == true)
                    && mask_slot(
                        index,
                        config["draftHideMode"].as_str().unwrap_or("all"),
                        gsi["playerTeam"].as_str().unwrap_or(""),
                    ),
            )?;
        }
        let right = config["minimapSide"] == "right";
        let box_data = minimap_source(config, "minimapBoxes").unwrap_or(&config["minimapBox"]);
        scaled(&self.minimap, Rect::from_json(box_data), reference, right)?;
        self.minimap.style().set_property(
            "opacity",
            &number(config.get("minimapOpacity").filter(|v| !v.is_null()), 0.92).to_string(),
        )?;
        let content = minimap_source(config, "minimapContentAreas").unwrap_or(&Value::Null);
        let or_default = |key: &str, default: f64| {
            let v = number(content.get(key), default);
            if v == 0.0 { default } else { v }
        };
        let width = or_default("width", 100.0);
        let x = number(content.get("left"), 0.0);
        for (key, value) in [
            ("left", if right { 100.0 - x - width } else { x }),
            ("top", number(content.get("top"), 0.0)),
            ("width", width),
            ("height", or_default("height", 100.0)),
        ] {
            self.layer.style().set_property(key, &format!("{value}%"))?;
        }
        self.layer
            .class_list()
            .toggle_with_force("rightSide", right)?;
        let style = match config["minimapStyle"].as_str() {
            Some("simple") => "simple",
            Some("empty") => "empty",
            _ => "realistic",
        };
        let src = format!("/assets/fake-minimap-vision-{style}.png?v={version}");
        if self.image.get_attribute("src").as_deref() != Some(&src) {
            self.image.set_attribute("src", &src)?;
        }
        visible(&self.minimap, visibility["minimap"] == true)?;
        let view = streamer::View::new(config, state);
        streamer::render(&mut self.stats, &view, reference, &version)?;
        goal::render(&mut self.goal, &view, reference)?;
        self.intel
            .render(&self.doc, config, state, reference, &version)?;
        self.spectator(config, gsi, reference, right)
    }
    fn spectator(&self, cfg: &Value, gsi: &Value, reference: Reference, right: bool) -> Result<()> {
        let settings = &cfg["spectatorMatchIntel"];
        let id = string(&gsi["activeMatchId"]);
        let id = if id.is_empty() || gsi["activeMatchId"] == 0 {
            string(&gsi["matchId"])
        } else {
            id
        };
        let show = settings["showSpectatorGameLabel"] != false && intel::spectator(gsi);
        if !show {
            return visible(&self.label, false);
        }
        let mut text = settings["spectatorGameLabelTemplate"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("Spectating game: {game_id}")
            .to_string();
        for key in [
            "{game_id}",
            "{match_id}",
            "{gameId}",
            "<gameId>",
            "<matchId>",
        ] {
            text = text.replace(key, id.trim());
        }
        let text: String = text.trim().chars().take(120).collect();
        self.label.set_text_content(Some(&text));
        scaled(&self.label, label_box(reference, cfg), reference, right)?;
        visible(&self.label, !text.is_empty())
    }
}

struct App {
    overlay: RefCell<Overlay>,
    prediction: RefCell<prediction::Prediction>,
    last: RefCell<Option<Rc<Value>>>,
}
impl App {
    fn receive(self: &Rc<Self>, data: &str) -> Result<()> {
        let value: Value =
            serde_json::from_str(data).map_err(|e| JsValue::from_str(&e.to_string()))?;
        if !value["config"].is_object() || !value["state"].is_object() {
            return Ok(());
        }
        self.overlay.borrow_mut().render(&value)?;
        self.last.replace(Some(Rc::new(value)));
        self.tick()
    }
    fn tick(self: &Rc<Self>) -> Result<()> {
        let Some(last) = self.last.borrow().clone() else {
            return Ok(());
        };
        let refresh = self.prediction.borrow_mut().render(&last)?;
        if let Some(id) = refresh {
            let app = self.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let result = refresh_prediction().await;
                let mut prediction = app.prediction.borrow_mut();
                if prediction.id != id {
                    return;
                }
                prediction.hold_until = js_sys::Date::now() + 4000.0;
                drop(prediction);
                if let Ok(data) = result
                    && let Err(e) = app.receive(&data)
                {
                    web_sys::console::error_1(&e);
                }
            });
        }
        Ok(())
    }
}
async fn refresh_prediction() -> Result<String> {
    use wasm_bindgen_futures::JsFuture;
    let win = web_sys::window().ok_or("Missing window")?;
    let request = web_sys::RequestInit::new();
    request.set_method("POST");
    let response: web_sys::Response = JsFuture::from(
        win.fetch_with_str_and_init("/api/twitch/predictions/active/refresh", &request),
    )
    .await?
    .dyn_into()?;
    if !response.ok() {
        return Err(JsValue::from_str("Prediction refresh failed"));
    }
    JsFuture::from(response.text()?)
        .await?
        .as_string()
        .ok_or_else(|| JsValue::from_str("Expected snapshot JSON"))
}

/// Subscribe once per OBS page. The local clock keeps prediction timers advancing between GSI updates.
#[wasm_bindgen]
pub fn start_overlay() -> Result<()> {
    let window = web_sys::window().ok_or("Missing browser window")?;
    let doc = window.document().ok_or("Missing document")?;
    let app = Rc::new(App {
        overlay: RefCell::new(Overlay::new(doc.clone())?),
        prediction: RefCell::new(prediction::Prediction::new(&doc)?),
        last: RefCell::new(None),
    });
    let stream = EventSource::new("/api/events")?;
    let on_message = app.clone();
    let msg = Closure::<dyn FnMut(MessageEvent) -> Result<()>>::new(move |event: MessageEvent| {
        on_message.receive(&event.data().as_string().ok_or("Expected SSE text")?)
    });
    stream.set_onmessage(Some(msg.as_ref().unchecked_ref()));
    msg.forget();
    let tick = Closure::<dyn FnMut() -> Result<()>>::new(move || {
        let _ = &stream;
        app.tick()
    });
    window.set_interval_with_callback_and_timeout_and_arguments_0(
        tick.as_ref().unchecked_ref(),
        1000,
    )?;
    tick.forget();
    Ok(())
}
