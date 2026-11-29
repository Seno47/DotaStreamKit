//! Typed DOM access shared by the dashboard's settings forms.
use serde_json::{Value, json};
use std::sync::LazyLock;
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Document, Element, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

static FORMS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("form-fields.json")).expect("bundled form schema")
});
fn doc() -> Document {
    web_sys::window().unwrap().document().unwrap()
}
fn display(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
pub(crate) fn value(el: &Element) -> String {
    if let Some(i) = el.dyn_ref::<HtmlInputElement>() {
        i.value()
    } else if let Some(i) = el.dyn_ref::<HtmlSelectElement>() {
        i.value()
    } else if let Some(i) = el.dyn_ref::<HtmlTextAreaElement>() {
        i.value()
    } else {
        String::new()
    }
}
pub(crate) fn set_value(el: &Element, s: &str) {
    if let Some(i) = el.dyn_ref::<HtmlInputElement>() {
        i.set_value(s)
    } else if let Some(i) = el.dyn_ref::<HtmlSelectElement>() {
        i.set_value(s)
    } else if let Some(i) = el.dyn_ref::<HtmlTextAreaElement>() {
        i.set_value(s)
    }
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.),
        _ => true,
    }
}
#[wasm_bindgen]
pub fn read_settings(group: &str) -> String {
    let doc = doc();
    let mut out = json!({});
    for row in FORMS["read"][group].as_array().into_iter().flatten() {
        let key = row[0].as_str().unwrap();
        let Some(el) = doc.get_element_by_id(row[1].as_str().unwrap()) else {
            continue;
        };
        out[key] = match row[2].as_str().unwrap() {
            "check" => json!(
                el.dyn_ref::<HtmlInputElement>()
                    .is_some_and(|i| i.checked())
            ),
            "number" => {
                let raw = value(&el);
                let raw = raw.trim();
                if raw.is_empty() {
                    row.get(3).cloned().unwrap_or(json!(0))
                } else {
                    json!(raw.parse::<f64>().ok())
                }
            }
            _ => {
                let s = value(&el);
                if s.is_empty() {
                    row.get(3).cloned().unwrap_or(json!(""))
                } else {
                    json!(s)
                }
            }
        };
    }
    out.to_string()
}
#[wasm_bindgen]
pub fn write_settings(group: &str, settings: &str) -> Result<(), JsError> {
    let cfg: Value = serde_json::from_str(settings)?;
    let doc = doc();
    let focused = doc.active_element();
    for row in FORMS["write"][group].as_array().into_iter().flatten() {
        let Some(el) = doc.get_element_by_id(row[0].as_str().unwrap()) else {
            continue;
        };
        let field = &cfg[row[1].as_str().unwrap()];
        let mode = row[2].as_str().unwrap();
        if mode.starts_with("check") {
            let checked = match mode {
                "checkDefault" => *field != false,
                "checkTimer" => *field != false && cfg["showAegisRoshan"] != false,
                "checkTrue" => *field == true,
                _ => truthy(field),
            };
            if let Some(i) = el.dyn_ref::<HtmlInputElement>() {
                i.set_checked(checked);
            }
        } else {
            if mode.starts_with("input") && focused.as_ref() == Some(&el) {
                continue;
            }
            let use_default = if mode == "inputNullable" {
                field.is_null()
            } else {
                !truthy(field)
            };
            let next = if use_default && row.get(3).is_some() {
                &row[3]
            } else {
                field
            };
            set_value(&el, &display(next));
        }
    }
    Ok(())
}
