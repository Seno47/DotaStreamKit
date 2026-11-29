//! Styling and progress for the configurable streamer MMR goal.
use super::streamer::{View, Widget, formatted_mmr};
use super::{Reference, Result, Value, number, visible};

const TEMPLATES: &[&str] = &[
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
fn label(s: &Value, part: &str, value: &str) -> String {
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
fn percent(n: f64) -> String {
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
fn style(w: &Widget, s: &Value) -> Result<(f64, f64)> {
    let chosen = s["streamerMmrGoalTemplate"]
        .as_str()
        .filter(|v| TEMPLATES.contains(v))
        .unwrap_or("classic");
    for t in TEMPLATES {
        w.root
            .class_list()
            .remove_1(&format!("streamer-goal-template-{t}"))?;
    }
    w.root
        .class_list()
        .add_1(&format!("streamer-goal-template-{chosen}"))?;
    w.root.set_attribute(
        "data-animated",
        if s["streamerMmrGoalAnimated"] == false {
            "false"
        } else {
            "true"
        },
    )?;
    w.root.set_attribute("data-goal-part", "root")?;
    let style = w.root.style();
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
    let doc = w.root.owner_document().ok_or("Missing document")?;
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
pub(super) fn render(w: &mut Widget, view: &View<'_>, reference: Reference) -> Result<()> {
    let s = view.settings;
    let goal = &view.stats["mmrGoal"];
    let phase_key = if view.live {
        "showStreamerMmrGoalInGame"
    } else if view.draft {
        "showStreamerMmrGoalDuringDraft"
    } else {
        "showStreamerMmrGoalInMenu"
    };
    if !view.available
        || s["showStreamerMmrGoal"] != true
        || goal.is_null()
        || s[phase_key] == false
    {
        return visible(&w.root, false);
    }
    w.prepare()?;
    let (width, height) = style(w, s)?;
    let progress = number(goal.get("progress"), 0.0).clamp(0.0, 100.0);
    let enabled = |part: &str| s[format!("showStreamerMmrGoal{part}")] != false;
    let metric = |key: &str| number(goal.get(key), 0.0).max(0.0).trunc();
    let remaining = metric("remainingMmr");
    let wins = metric("wins");
    let losses = metric("losses");
    w.line(
        "Percent",
        &format!("{}%", percent(progress)),
        enabled("Progress"),
    )?;
    w.part("Progress")?.set_hidden(!enabled("Progress"));
    w.part("Fill")?
        .style()
        .set_property("width", &format!("{progress}%"))?;
    for (part, key, show) in [
        ("Current", "currentMmr", enabled("Current")),
        ("Start", "startMmr", s["showStreamerMmrGoalStart"] == true),
        ("Target", "targetMmr", enabled("Target")),
    ] {
        w.line(part, &label(s, part, &formatted_mmr(metric(key))), show)?;
    }
    w.root.set_attribute(
        "data-background-hidden",
        if enabled("Background") {
            "false"
        } else {
            "true"
        },
    )?;
    let delta = if remaining > 0.0 {
        label(s, "Delta", &formatted_mmr(remaining))
    } else {
        "DONE".to_owned()
    };
    w.line("Delta", &delta, enabled("Delta"))?;
    w.line(
        "Record",
        &format!("W {wins} - L {losses}"),
        enabled("Record"),
    )?;
    let rate = if wins + losses > 0.0 && goal.get("winRate") != Some(&Value::Null) {
        format!("{}% WR", percent(number(goal.get("winRate"), 0.0)))
    } else {
        "- WR".into()
    };
    w.line("WinRate", &rate, enabled("WinRate"))?;
    let eta = if remaining > 0.0 {
        format!("{}W", number(goal.get("requiredWins"), 0.0).max(0.0))
    } else {
        "DONE".into()
    };
    w.line("Eta", &eta, enabled("Eta"))?;
    w.part("Meta")?.set_hidden(
        !enabled("Current")
            && s["showStreamerMmrGoalStart"] != true
            && !enabled("Target")
            && !enabled("Delta"),
    );
    w.part("Kpis")?
        .set_hidden(!enabled("Record") && !enabled("WinRate") && !enabled("Eta"));
    w.root
        .class_list()
        .toggle_with_force("complete", remaining <= 0.0)?;
    let (x, y, key) = if view.live {
        (
            if view.right { 385.0 } else { 1110.0 },
            176.0,
            "streamerMmrGoalGame",
        )
    } else {
        (
            if view.right { 1060.0 } else { 390.0 },
            132.0,
            "streamerMmrGoalMenu",
        )
    };
    let positions = &s["overlayPositions"];
    let offset = positions
        .get(key)
        .filter(|v| !v.is_null())
        .unwrap_or(&positions["streamerMmrGoal"]);
    view.place(
        &w.root,
        reference,
        super::Rect::top(x, y, width, height),
        offset,
    )?;
    visible(&w.root, true)
}
