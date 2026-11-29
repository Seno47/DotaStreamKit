//! Twitch overlay countdown, final refresh window, and animated outcome percentages.
use super::streamer::View;
use super::{
    Document, HtmlElement, Rect, Reference, Result, Value, element, number, required, scaled,
    string, visible,
};
use dota_browser_ui::goal::formatted_mmr;
use gloo_render::{AnimationFrame, request_animation_frame};
use js_sys::Date;
use std::{cell::RefCell, rc::Rc};

struct Nodes {
    title: HtmlElement,
    timer: HtmlElement,
    fills: [HtmlElement; 2],
    labels: [HtmlElement; 2],
}
impl Nodes {
    fn new(root: &HtmlElement) -> Result<Self> {
        let doc = root.owner_document().ok_or("Missing document")?;
        let title = element(&doc, "div", "predictionOverlayTitle")?;
        let bar = element(&doc, "div", "predictionOverlayBar")?;
        let timer = element(&doc, "div", "predictionOverlayTimer")?;
        let fills = [element(&doc, "span", "")?, element(&doc, "span", "")?];
        let labels = [element(&doc, "span", "")?, element(&doc, "span", "")?];
        for el in fills.iter().chain(&labels) {
            bar.append_child(el)?;
        }
        for el in [&title, &bar, &timer] {
            root.append_child(el)?;
        }
        Ok(Self {
            title,
            timer,
            fills,
            labels,
        })
    }
}
#[derive(Default)]
struct Label {
    title: String,
    points: f64,
    compact: bool,
}
struct Animation {
    id: String,
    nodes: [HtmlElement; 2],
    labels: [Label; 2],
    values: [f64; 2],
    targets: [f64; 2],
    starts: [f64; 2],
    started: f64,
    frame: Option<AnimationFrame>,
}
impl Animation {
    fn write(&self) {
        for i in 0..2 {
            let label = &self.labels[i];
            let mut text = format!("{} {}%", label.title, self.values[i]);
            if !label.compact {
                text.push_str(&format!(" ({})", formatted_mmr(label.points)));
            }
            if self.nodes[i].text_content().as_deref() != Some(&text) {
                self.nodes[i].set_text_content(Some(&text));
            }
        }
    }
}
fn frame(animation: &Rc<RefCell<Animation>>) {
    let weak = Rc::downgrade(animation);
    let next = request_animation_frame(move |now| {
        let Some(animation) = weak.upgrade() else {
            return;
        };
        let mut a = animation.borrow_mut();
        let progress = ((now - a.started) / 700.0).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - progress).powi(3);
        a.values =
            std::array::from_fn(|i| (a.starts[i] + (a.targets[i] - a.starts[i]) * eased).round());
        a.write();
        a.frame.take();
        drop(a);
        if progress < 1.0 {
            frame(&animation);
        }
    });
    animation.borrow_mut().frame = Some(next);
}

pub(super) struct Prediction {
    root: HtmlElement,
    nodes: Option<Nodes>,
    animation: Option<Rc<RefCell<Animation>>>,
    pub id: String,
    requested: bool,
    pub hold_until: f64,
}
impl Prediction {
    pub fn new(doc: &Document) -> Result<Self> {
        Ok(Self {
            root: required(doc, "predictionOverlay")?,
            nodes: None,
            animation: None,
            id: String::new(),
            requested: false,
            hold_until: 0.0,
        })
    }
    fn hide(&mut self) -> Result<()> {
        self.animation.take();
        visible(&self.root, false)
    }
    fn animate(&mut self, labels: [Label; 2], targets: [f64; 2], nodes: [HtmlElement; 2]) {
        if self
            .animation
            .as_ref()
            .is_none_or(|a| a.borrow().id != self.id)
        {
            let a = Animation {
                id: self.id.clone(),
                nodes,
                labels,
                values: targets,
                targets,
                starts: targets,
                started: 0.0,
                frame: None,
            };
            a.write();
            self.animation = Some(Rc::new(RefCell::new(a)));
            return;
        }
        if let Some(animation) = &self.animation {
            let mut a = animation.borrow_mut();
            a.labels = labels;
            if targets == a.targets {
                a.write();
                return;
            }
            a.frame.take();
            a.starts = a.values;
            a.targets = targets;
            a.started = web_sys::window()
                .and_then(|w| w.performance())
                .map(|p| p.now())
                .unwrap_or(0.0);
            drop(a);
            frame(animation);
        }
    }
    pub fn render(&mut self, snapshot: &Value) -> Result<Option<String>> {
        let state = &snapshot["state"];
        let config = &snapshot["config"];
        let p = &state["activePrediction"];
        let id = string(&p["id"]);
        if id != self.id {
            self.id = id;
            self.requested = false;
            self.hold_until = 0.0;
        }
        if self.id.is_empty() {
            self.hide()?;
            return Ok(None);
        }
        let cfg = if p["profile"] == "spectator" && !config["spectatorPredictions"].is_null() {
            &config["spectatorPredictions"]
        } else {
            &config["predictions"]
        };
        let window = number(
            p.get("predictionWindowSeconds")
                .filter(|v| !v.is_null())
                .or_else(|| cfg.get("windowSeconds")),
            number(cfg.get("windowSeconds"), 180.0),
        )
        .clamp(0.0, 1800.0);
        let created = Date::parse(p["createdAt"].as_str().unwrap_or(""));
        let now = Date::now();
        let seconds = if created.is_finite() && window > 0.0 {
            ((created + window * 1000.0 - now) / 1000.0).ceil().max(0.0) as u64
        } else {
            0
        };
        let refresh = if seconds == 0 && !self.requested {
            self.requested = true;
            self.hold_until = now + 4000.0;
            Some(self.id.clone())
        } else {
            None
        };
        let status = p["status"].as_str().unwrap_or("").to_ascii_uppercase();
        let show = match status.as_str() {
            "ACTIVE" => seconds > 0 || now < self.hold_until,
            "LOCKED" => now < self.hold_until,
            _ => false,
        };
        let outcomes = p["outcomes"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if !show || outcomes.len() < 2 {
            self.hide()?;
            return Ok(refresh);
        }
        let yes = outcomes
            .iter()
            .position(|o| o["kind"] == "yes")
            .unwrap_or(0);
        let no = outcomes
            .iter()
            .enumerate()
            .position(|(i, o)| i != yes && o["kind"] == "no")
            .unwrap_or(if yes == 0 { 1 } else { 0 });
        let indices = [yes, no];
        let points = indices.map(|i| {
            number(outcomes[i].get("channelPoints"), 0.0)
                .trunc()
                .max(0.0)
        });
        let total = points[0] + points[1];
        let ratio = if total > 0.0 {
            100.0 * (points[0] / total)
        } else {
            50.0
        };
        let first = ratio.clamp(24.0, 76.0);
        let layout = [first, 100.0 - first];
        let display = if total > 0.0 {
            [ratio.round(), 100.0 - ratio.round()]
        } else {
            [0.0; 2]
        };
        if self.nodes.is_none() {
            self.nodes = Some(Nodes::new(&self.root)?);
        }
        let nodes = self.nodes.as_ref().ok_or("Missing prediction nodes")?;
        nodes
            .title
            .set_text_content(Some(p["title"].as_str().unwrap_or("")));
        nodes
            .timer
            .set_text_content(Some(&format!("{}:{:02}", seconds / 60, seconds % 60)));
        let mut labels = [Label::default(), Label::default()];
        for (i, index) in indices.into_iter().enumerate() {
            let o = &outcomes[index];
            let colour = o["color"].as_str().unwrap_or("").to_ascii_lowercase();
            let class = if o["kind"] == "no" || colour.contains("pink") || colour.contains("no") {
                "no"
            } else {
                "yes"
            };
            let compact = layout[i] <= 28.0;
            nodes.fills[i].set_class_name(&format!("predictionOverlayFill {class}"));
            nodes.fills[i]
                .style()
                .set_property("flex-basis", &format!("{}%", layout[i]))?;
            nodes.labels[i].set_class_name(&format!(
                "predictionOverlayLabel {class}{}",
                if compact { " compact" } else { "" }
            ));
            nodes.labels[i].style().set_property(
                "left",
                &format!("{}%", if i == 0 { 0.0 } else { layout[0] }),
            )?;
            nodes.labels[i]
                .style()
                .set_property("width", &format!("{}%", layout[i]))?;
            let title = o["title"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(if index == 0 { "Yes" } else { "No" });
            labels[i] = Label {
                points: points[i],
                compact,
                title: String::from_utf16_lossy(&title.encode_utf16().take(25).collect::<Vec<_>>()),
            };
        }
        self.animate(labels, display, nodes.labels.clone());
        let protection = &config["protection"];
        let offset =
            &View::new(protection, state).settings["overlayPositions"]["predictionOverlay"];
        scaled(
            &self.root,
            Rect::top(
                610.0 + number(offset.get("x"), 0.0),
                104.0 + number(offset.get("y"), 0.0),
                700.0,
                96.0,
            ),
            Reference::new(&protection["referenceSize"]),
            false,
        )?;
        visible(&self.root, true)?;
        Ok(refresh)
    }
}
