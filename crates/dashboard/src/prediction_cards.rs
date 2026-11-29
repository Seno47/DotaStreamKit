//! DOM for the own-game and spectator prediction editors.
use crate::browser::{doc, elements, label_text};
use crate::catalog::translate;
use crate::forms::{set_value, value};
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Element, HtmlElement, HtmlInputElement, HtmlSelectElement};
type Result<T> = std::result::Result<T, JsValue>;
const OWN: &[(&str, &str)] = &[
    ("clock_minutes", "metricClockMinutes"),
    ("kills", "metricKills"),
    ("deaths", "metricDeaths"),
    ("assists", "metricAssists"),
    ("last_hits", "metricLastHits"),
    ("denies", "metricDenies"),
    ("level", "metricLevel"),
    ("team_kills", "metricTeamKills"),
    ("team_deaths", "metricTeamDeaths"),
    ("team_assists", "metricTeamAssists"),
    ("enemy_kills", "metricEnemyKills"),
    ("enemy_deaths", "metricEnemyDeaths"),
    ("enemy_assists", "metricEnemyAssists"),
    ("total_kills", "metricTotalKills"),
    ("total_deaths", "metricTotalDeaths"),
    ("total_assists", "metricTotalAssists"),
];
const SPECTATOR: &[(&str, &str)] = &[
    ("clock_minutes", "metricClockMinutes"),
    ("radiant_kills", "metricRadiantKills"),
    ("radiant_deaths", "metricRadiantDeaths"),
    ("radiant_assists", "metricRadiantAssists"),
    ("dire_kills", "metricDireKills"),
    ("dire_deaths", "metricDireDeaths"),
    ("dire_assists", "metricDireAssists"),
    ("total_kills", "metricTotalKills"),
    ("total_deaths", "metricTotalDeaths"),
    ("total_assists", "metricTotalAssists"),
];
const CONDITIONS: &[(&str, &str)] = &[
    ("game_duration_at_least", "conditionGameDuration"),
    ("metric_reaches_target", "conditionReachTarget"),
    ("metric_by_minute", "conditionByMinute"),
];

const FIELDS: &[(&str, &str)] = &[
    ("weight", "weight"),
    ("condition", "condition"),
    ("metric", "metric"),
    ("min", "targetFrom"),
    ("max", "targetTo"),
    ("minMinute", "minuteFrom"),
    ("maxMinute", "minuteTo"),
    ("titleTemplate", "title"),
    ("yesTitle", "yesOutcome"),
    ("noTitle", "noOutcome"),
];
fn parse(s: &str) -> Result<Value> {
    serde_json::from_str(s).map_err(|e| e.to_string().into())
}
fn field(card: &Element, key: &str) -> Option<Element> {
    card.query_selector(&format!("[data-field={key}]"))
        .ok()
        .flatten()
}
fn field_label(card: &Element, key: &str) -> Option<Element> {
    card.query_selector(&format!("[data-field-label={key}]"))
        .ok()
        .flatten()
}
fn set_hidden(el: Option<Element>, hidden: bool) {
    if let Some(el) = el.and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        el.set_hidden(hidden);
    }
}
fn content(el: Option<Element>, s: &str) {
    if let Some(el) = el {
        el.set_text_content(Some(s));
    }
}
fn option(parent: &Element, val: &str, text: &str) -> Result<()> {
    let opt = doc().create_element("option")?;
    opt.set_attribute("value", val)?;
    opt.set_text_content(Some(text));
    parent.append_child(&opt)?;
    Ok(())
}
fn metric_list(profile: &str) -> &'static [(&'static str, &'static str)] {
    if profile == "spectator" {
        SPECTATOR
    } else {
        OWN
    }
}
#[wasm_bindgen]
pub fn options(
    select: Option<HtmlSelectElement>,
    lang: &str,
    profile: &str,
    conditions: bool,
) -> Result<()> {
    let Some(el) = select else { return Ok(()) };
    let (defs, default) = if conditions {
        (CONDITIONS, "game_duration_at_least")
    } else {
        (metric_list(profile), "clock_minutes")
    };
    let previous = el.value();
    let mut selected = if previous.is_empty() {
        default
    } else {
        &previous
    };
    if conditions && !defs.iter().any(|(value, _)| *value == selected) {
        selected = default;
    }
    el.set_text_content(None);
    for (v, key) in defs {
        option(&el, v, translate(lang, key))?;
    }
    el.set_value(selected);
    Ok(())
}
fn text_field(card: &Element, key: &str, fallback: &str) -> String {
    field(card, key)
        .map(|e| value(&e))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}
#[wasm_bindgen]
pub fn condition_fields(card: Option<Element>) {
    let Some(card) = card.filter(|c| c.get_attribute("data-custom").as_deref() == Some("true"))
    else {
        return;
    };
    let condition = text_field(&card, "condition", "game_duration_at_least");
    let duration = condition == "game_duration_at_least";
    for key in ["metric", "min", "max"] {
        set_hidden(field_label(&card, key), duration);
    }
    for key in ["minMinute", "maxMinute"] {
        set_hidden(
            field_label(&card, key),
            !duration && condition != "metric_by_minute",
        );
    }
}
fn localize_card(card: &Element, def: &Value, lang: &str, title: &str) -> Result<()> {
    content(card.query_selector("[data-type-title]")?, title);
    content(
        card.query_selector("[data-type-description]")?,
        translate(lang, def["descriptionKey"].as_str().unwrap_or("")),
    );
    if let Some(check) = field(card, "enabled") {
        label_text(check.closest("label")?, translate(lang, "enabled"))?;
    }
    if let Some(btn) = card.query_selector("[data-delete-template]")? {
        for a in ["title", "aria-label"] {
            btn.set_attribute(a, translate(lang, "deleteTemplate"))?;
        }
    }
    for (k, label) in FIELDS {
        label_text(field_label(card, k), translate(lang, label))?;
    }
    for (name, defs) in [
        ("condition", CONDITIONS),
        ("metric", OWN),
        ("metric", SPECTATOR),
    ] {
        if let Some(select) = field(card, name) {
            for (v, k) in defs {
                content(
                    select.query_selector(&format!("option[value={v}]"))?,
                    translate(lang, k),
                );
            }
        }
    }
    content(
        card.query_selector("[data-preview-label]")?,
        translate(lang, "preview"),
    );
    condition_fields(Some(card.clone()));
    Ok(())
}
#[wasm_bindgen]
pub fn prediction_cards(
    root: Element,
    select: Element,
    defs: &str,
    lang: &str,
    profile: &str,
    build: bool,
) -> Result<()> {
    let defs = parse(defs)?;
    let doc = doc();
    if build {
        root.set_text_content(None);
        select.set_text_content(None);
    }
    for (i, def) in defs.as_array().into_iter().flatten().enumerate() {
        let id = def["type"].as_str().unwrap_or("");
        let label = def["label"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| translate(lang, def["labelKey"].as_str().unwrap_or("")));
        let card = if build {
            option(&select, id, label)?;
            let card = doc.create_element("section")?;
            card.set_class_name("prediction-type");
            card.set_attribute("data-type", id)?;
            card.set_attribute(
                "data-custom",
                if def["custom"] == true {
                    "true"
                } else {
                    "false"
                },
            )?;
            card.set_inner_html(include_str!("prediction-card.html"));
            set_hidden(
                card.query_selector("[data-delete-template]")?,
                def["savedCustom"] != true,
            );
            if def["custom"] == true {
                if let Some(metric) = field(&card, "metric") {
                    for (v, k) in metric_list(profile) {
                        option(&metric, v, translate(lang, k))?;
                    }
                }
            } else {
                for k in ["condition", "metric"] {
                    if let Some(el) = field_label(&card, k) {
                        el.remove();
                    }
                }
            }
            for k in ["min", "max", "minMinute", "maxMinute"] {
                if !def["ranges"]
                    .as_array()
                    .is_some_and(|r| r.iter().any(|v| v == k))
                    && let Some(el) = field_label(&card, k)
                {
                    el.remove();
                }
            }
            for (key, label) in [("yes", "yes"), ("no", "no")] {
                content(
                    card.query_selector(&format!("[data-preview-{key}]"))?,
                    translate(lang, label),
                );
            }
            root.append_child(&card)?;
            card
        } else {
            content(select.children().item(i as u32), label);
            let Some(card) = root.children().item(i as u32) else {
                continue;
            };
            card
        };
        localize_card(&card, def, lang, label)?;
    }
    Ok(())
}
fn as_text(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        s.to_owned()
    } else if v.is_null() {
        String::new()
    } else {
        v.to_string()
    }
}
#[wasm_bindgen]
pub fn prediction_values(root: Element, types: &str, custom: &str) -> Result<()> {
    let types = parse(types)?;
    let custom = parse(custom)?;
    let active = doc().active_element();
    for card in elements(root.query_selector_all("[data-type]")?) {
        let id = card.get_attribute("data-type").unwrap_or_default();
        let cfg = types
            .get(&id)
            .or_else(|| custom.as_array()?.iter().find(|v| v["id"] == id))
            .unwrap_or(&Value::Null);
        for key in [
            "enabled",
            "weight",
            "condition",
            "metric",
            "min",
            "max",
            "minMinute",
            "maxMinute",
            "titleTemplate",
            "yesTitle",
            "noTitle",
        ] {
            let Some(el) = field(&card, key) else {
                continue;
            };
            if active.as_ref() == Some(&el) {
                continue;
            }
            if key == "enabled" {
                if let Some(el) = el.dyn_ref::<HtmlInputElement>() {
                    el.set_checked(cfg[key] != false);
                }
                continue;
            }
            let curr = &cfg[key];
            let text = as_text(curr);
            let next = match key {
                "weight" if curr.is_null() => "1".into(),
                "condition" if text.is_empty() => "game_duration_at_least".into(),
                "metric" if text.is_empty() => "clock_minutes".into(),
                "min" | "max" if curr.is_null() => {
                    if cfg["min"].is_null() {
                        "0".into()
                    } else {
                        as_text(&cfg["min"])
                    }
                }
                "minMinute" | "maxMinute" if curr.is_null() => {
                    if cfg["minMinute"].is_null() {
                        "10".into()
                    } else {
                        as_text(&cfg["minMinute"])
                    }
                }
                "yesTitle" if text.is_empty() => "Да".into(),
                "noTitle" if text.is_empty() => "Нет".into(),
                _ => text,
            };
            set_value(&el, &next);
        }
        condition_fields(Some(card));
    }
    Ok(())
}
fn numeric(v: &str) -> Value {
    let v = v.trim();
    if v.is_empty() {
        json!(0)
    } else {
        json!(v.parse::<f64>().ok())
    }
}
#[wasm_bindgen]
pub fn collect_predictions(root: Element, defs: &str, custom: bool) -> Result<String> {
    let defs = parse(defs)?;
    let mut types = json!({});
    let mut templates = vec![];
    for (i, def) in defs.as_array().into_iter().flatten().enumerate() {
        if (def["savedCustom"] == true) != custom {
            continue;
        }
        let Some(card) = root.children().item(i as u32) else {
            continue;
        };
        let id = def["type"].as_str().unwrap_or("");
        let input = |k: &str, d: &str| text_field(&card, k, d);
        let mut v = json!({"enabled":field(&card,"enabled").and_then(|e|e.dyn_into::<HtmlInputElement>().ok()).map(|e|e.checked()),"weight":numeric(&input("weight",if custom{"1"}else{"0"}))});
        for (k, d) in [
            ("condition", "game_duration_at_least"),
            ("metric", "clock_minutes"),
        ] {
            v[k] = json!(input(k, if custom { d } else { "" }));
        }
        for k in ["titleTemplate", "yesTitle", "noTitle"] {
            v[k] = json!(input(k, "").trim());
        }
        for k in ["min", "max", "minMinute", "maxMinute"] {
            if field(&card, k).is_some() || custom {
                let fallback = match (custom, k) {
                    (true, "max") => as_text(&v["min"]),
                    (true, "minMinute") => "10".into(),
                    (true, "maxMinute") => as_text(&v["minMinute"]),
                    _ => "0".into(),
                };
                v[k] = numeric(&input(k, &fallback));
            }
        }
        if custom {
            v["id"] = json!(id);
            let title = input("titleTemplate", id);
            v["label"] = json!(
                def["label"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| String::from_utf16_lossy(
                        &title.encode_utf16().take(60).collect::<Vec<_>>()
                    ))
            );
            templates.push(v);
        } else {
            types[id] = v;
        }
    }
    Ok(if custom { json!(templates) } else { types }.to_string())
}
