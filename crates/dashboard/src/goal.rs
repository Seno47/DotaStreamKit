//! Draw the live MMR preview with the same styles and number formats as OBS.
use dota_browser_ui::{
    goal::{formatted_mmr, label, percent, style},
    number,
};
use serde_json::Value;
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::HtmlElement;

fn part(root: &HtmlElement, key: &str, alternate: &str) -> Result<Option<HtmlElement>, JsValue> {
    let lower = key.to_ascii_lowercase();
    let selector = format!("#streamerGoalPreview{key}, [data-goal-preview=\"{lower}\"]");
    let picked = match root.query_selector(&selector)? {
        Some(v) => Some(v),
        None if key == "Target" => match root.query_selector("[data-goal-part=target]")? {
            Some(el) => Some(el),
            None => root.query_selector(alternate)?,
        },
        None => root.query_selector(alternate)?,
    };
    Ok(picked.and_then(|v| v.dyn_into().ok()))
}
fn text(el: &Option<HtmlElement>, value: &str) {
    if let Some(el) = el
        && el.text_content().as_deref() != Some(value)
    {
        el.set_text_content(Some(value));
    }
}
fn hide(el: &Option<HtmlElement>, hidden: bool) {
    if let Some(el) = el {
        el.set_hidden(hidden);
    }
}
pub(crate) fn draw_goal(
    root: Option<HtmlElement>,
    goal: &str,
    settings: &str,
) -> Result<(), JsValue> {
    let Some(root) = root else { return Ok(()) };
    let root = if root.class_list().contains("streamer-goal-preview") {
        root
    } else {
        root.query_selector(".streamer-goal-preview")?
            .and_then(|v| v.dyn_into().ok())
            .unwrap_or(root)
    };
    let g: Value = serde_json::from_str(goal).map_err(|e| e.to_string())?;
    let s: Value = serde_json::from_str(settings).map_err(|e| e.to_string())?;
    style(&root, &s)?;
    let n = |key: &str| number(g.get(key), 0.);
    let enabled = |key: &str| s[format!("showStreamerMmrGoal{key}")] != false;
    let has_goal = n("targetMmr") > 0.;
    let remaining = n("remainingMmr");
    let progress = n("progress");
    root.set_attribute("data-empty", if has_goal { "false" } else { "true" })?;
    root.set_attribute(
        "data-background-hidden",
        if enabled("Background") {
            "false"
        } else {
            "true"
        },
    )?;
    root.class_list()
        .toggle_with_force("complete", has_goal && remaining <= 0.)?;
    let bar = part(&root, "Bar", ".streamer-goal-preview-bar")?;
    let pct = part(&root, "Percent", ".streamer-goal-preview-bar b")?;
    text(&pct, &format!("{}%", percent(progress)));
    hide(&pct, !enabled("Progress"));
    hide(&bar, !enabled("Progress"));
    if let Some(fill) = part(&root, "Fill", ".streamer-goal-preview-bar span")? {
        fill.style()
            .set_property("width", &format!("{}%", progress.clamp(0., 100.)))?;
    }
    let mut meta = false;
    let mut kpis = false;
    for (id, key, selector) in [
        ("Current", "currentMmr", ".streamer-goal-preview-meta b"),
        ("Start", "startMmr", "[data-goal-part=start]"),
        ("Target", "targetMmr", ".streamer-goal-preview-meta span"),
        ("Delta", "remainingMmr", ".streamer-goal-preview-meta em"),
    ] {
        let el = part(&root, id, selector)?;
        let on = if id == "Start" {
            s["showStreamerMmrGoalStart"] == true
        } else {
            enabled(id)
        };
        let contents = if id == "Delta" && has_goal && remaining <= 0. {
            "DONE".into()
        } else {
            label(
                &s,
                id,
                &formatted_mmr(if id == "Delta" && !has_goal {
                    0.
                } else {
                    n(key)
                }),
            )
        };
        text(&el, &contents);
        hide(&el, !on);
        meta |= on;
    }
    let record = format!("W {} - L {}", n("wins"), n("losses"));
    let rate = if g["winRate"].is_null() {
        "- WR".into()
    } else {
        format!("{}% WR", percent(n("winRate")))
    };
    let eta = if has_goal && remaining <= 0. {
        "DONE".into()
    } else {
        format!("{}W", if has_goal { n("requiredWins") } else { 0. })
    };
    for (id, selector, contents) in [
        (
            "Record",
            ".streamer-goal-preview-kpis span:nth-child(1)",
            record,
        ),
        (
            "WinRate",
            ".streamer-goal-preview-kpis span:nth-child(2)",
            rate,
        ),
        ("Eta", ".streamer-goal-preview-kpis span:nth-child(3)", eta),
    ] {
        let el = part(&root, id, selector)?;
        text(&el, &contents);
        hide(&el, !enabled(id));
        kpis |= enabled(id);
    }
    for (id, selector, on) in [
        ("Current", ".streamer-goal-preview-meta b", meta),
        (
            "Record",
            ".streamer-goal-preview-kpis span:nth-child(1)",
            kpis,
        ),
    ] {
        hide(
            &part(&root, id, selector)?.and_then(|e| e.parent_element()?.dyn_into().ok()),
            !on,
        );
    }
    Ok(())
}
