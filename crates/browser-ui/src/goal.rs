//! Appearance, measurements and number formats for the streamer goal widget.
use crate::number;
use serde_json::Value;
pub const TEMPLATES: &[&str] = &[
    "classic",
    "bubbles",
    "neon",
    "minimal",
    "lightning",
    "eye",
    "scanner",
    "shimmer",
    "comet",
    "aurora",
    "pulse",
    "segments",
    "liquid",
    "equalizer",
    "heartbeat",
    "sparks",
    "glitch",
];
const DURATIONS: &[(&str, f64)] = &[
    ("bubbles", 1.7),
    ("shine", 2.1),
    ("diagonal", 1.15),
    ("diagonal-sweep", 1.7),
    ("eye", 3.8),
    ("scanner", 2.1),
    ("shimmer", 1.9),
    ("comet", 1.6),
    ("aurora", 3.4),
    ("pulse", 2.4),
    ("segments", 1.25),
    ("liquid", 2.8),
    ("equalizer", 1.2),
    ("heartbeat", 1.7),
    ("sparks", 1.4),
    ("glitch", 1.8),
    ("custom-shine", 1.8),
    ("custom-bubbles", 2.4),
    ("custom-pulse", 1.8),
    ("custom-diagonal", 1.15),
    ("custom-diagonal-sweep", 1.7),
    ("custom-eye", 3.8),
    ("custom-scanner", 2.6),
    ("custom-sparks", 1.7),
    ("custom-glitch", 2.8),
];
fn text(v: &Value, default: &str, max: usize) -> String {
    let value = v.as_str().unwrap_or(default);
    String::from_utf16_lossy(&value.encode_utf16().take(max).collect::<Vec<_>>())
}
pub fn label(s: &Value, part: &str, value: &str) -> String {
    let (pre, post) = match part {
        "Start" => ("", " → "),
        "Target" => ("/ ", ""),
        "Delta" => ("+", ""),
        _ => ("", ""),
    };
    let prefix = text(&s[format!("streamerMmrGoal{part}Prefix")], pre, 24);
    let suffix = text(&s[format!("streamerMmrGoal{part}Suffix")], post, 24);
    format!("{prefix}{value}{suffix}")
}
pub fn percent(n: f64) -> String {
    if !n.is_finite() {
        return "0".into();
    }
    if n.fract() == 0.0 {
        return n.to_string();
    }
    js_sys::Number::from(n)
        .to_fixed(1)
        .ok()
        .and_then(|j| j.as_string())
        .unwrap_or_default()
}
pub fn style(root: &web_sys::HtmlElement, s: &Value) -> Result<(f64, f64), wasm_bindgen::JsValue> {
    let chosen = s["streamerMmrGoalTemplate"]
        .as_str()
        .filter(|v| TEMPLATES.contains(v))
        .unwrap_or("classic");
    for t in TEMPLATES {
        root.class_list()
            .remove_1(&format!("streamer-goal-template-{t}"))?;
    }
    root.class_list()
        .add_1(&format!("streamer-goal-template-{chosen}"))?;
    root.set_attribute(
        "data-animated",
        if s["streamerMmrGoalAnimated"] == false {
            "false"
        } else {
            "true"
        },
    )?;
    root.set_attribute("data-goal-part", "root")?;
    let style = root.style();
    for (name, prop, default) in [
        ("FillStart", "fill-start", "#63c9ff"),
        ("FillEnd", "fill-end", "#8df0a1"),
        ("Track", "track", "#101720"),
        ("Accent", "accent", "#ffdf91"),
        ("Text", "text", "#f8f1df"),
    ] {
        let raw = s[format!("streamerMmrGoal{name}")]
            .as_str()
            .unwrap_or("")
            .trim();
        let color = if raw.len() == 7
            && raw.starts_with('#')
            && raw.as_bytes()[1..].iter().all(|b| b.is_ascii_hexdigit())
        {
            raw.to_ascii_lowercase()
        } else {
            default.to_string()
        };
        style.set_property(&format!("--goal-{prop}"), &color)?;
    }
    let dim = |name: &str, min: f64, max: f64, default: f64| {
        number(s.get(format!("streamerMmrGoal{name}")), default).clamp(min, max)
    };
    let mut width = 420.0;
    let mut height = 88.0;
    for (name, prop, min, max, default) in [
        ("BarHeight", "bar-height", 8.0, 64.0, 13.0),
        ("BarRadius", "bar-radius", 0.0, 40.0, 7.0),
        ("Glow", "glow", 0.0, 30.0, 12.0),
        ("PaddingTop", "padding-top", 0.0, 48.0, 10.0),
        ("PaddingRight", "padding-right", 0.0, 48.0, 10.0),
        ("PaddingBottom", "padding-bottom", 0.0, 48.0, 10.0),
        ("PaddingLeft", "padding-left", 0.0, 48.0, 10.0),
    ] {
        let px = dim(name, min, max, default);
        match name {
            "PaddingLeft" | "PaddingRight" => width += px - default,
            "BarHeight" | "PaddingTop" | "PaddingBottom" => height += px - default,
            _ => {}
        }
        style.set_property(&format!("--goal-{prop}"), &format!("{px}px"))?;
    }
    let speed = dim("AnimationSpeed", 0.25, 3.0, 1.0);
    let scale = (1000.0 / speed).round() / 1000.0;
    style.set_property("--goal-animation-scale", &scale.to_string())?;
    for (name, sec) in DURATIONS {
        let duration = sec * scale.clamp(1.0 / 3.0, 4.0);
        let fixed = js_sys::Number::from(duration)
            .to_fixed(3)?
            .as_string()
            .unwrap_or_default();
        style.set_property(
            &format!("--goal-duration-{name}"),
            &format!("{}s", fixed.parse::<f64>().unwrap_or(duration)),
        )?;
    }
    let css = text(&s["streamerMmrGoalCustomCss"], "", 8000);
    let doc = root.owner_document().ok_or("Missing document")?;
    let old = doc.get_element_by_id("streamerMmrGoalCustomCssStyle");
    if css.is_empty() {
        if let Some(el) = old {
            el.remove();
        }
    } else {
        let el = if let Some(el) = old {
            el
        } else {
            let el = doc.create_element("style")?;
            el.set_id("streamerMmrGoalCustomCssStyle");
            doc.query_selector("head")?
                .ok_or("Missing head")?
                .append_child(&el)?;
            el
        };
        if el.text_content().as_deref() != Some(css.as_str()) {
            el.set_text_content(Some(&css));
        }
    }
    Ok((width.max(300.0), height.max(48.0)))
}
pub fn formatted_mmr(v: f64) -> String {
    let digits = (v.max(0.0).trunc() as u64).to_string();
    let mut formatted = String::new();
    for (i, c) in digits.char_indices() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(c);
    }
    formatted
}
