use serde_json::Value;
use std::{collections::HashMap, sync::LazyLock};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Document, Element, Node};

pub(crate) fn doc() -> Document {
    web_sys::window()
        .and_then(|win| win.document())
        .expect("dashboard document")
}
pub(crate) fn elements(list: web_sys::NodeList) -> impl Iterator<Item = Element> {
    (0..list.length()).filter_map(move |i| list.item(i)?.dyn_into().ok())
}
#[wasm_bindgen]
pub fn translate(language: &str, key: &str) -> String {
    crate::catalog::translate(language, key).into()
}
#[wasm_bindgen]
pub fn language(setting: &str) -> String {
    if matches!(setting, "en" | "ru") {
        return setting.into();
    }
    let nav = web_sys::window().expect("dashboard window").navigator();
    let langs = nav.languages();
    let ru = if langs.length() == 0 {
        nav.language()
            .unwrap_or_else(|| "ru".into())
            .to_lowercase()
            .starts_with("ru")
    } else {
        langs.iter().any(|v| {
            v.as_string()
                .is_some_and(|s| s.to_lowercase().starts_with("ru"))
        })
    };
    if ru { "ru".into() } else { "en".into() }
}
#[wasm_bindgen]
pub fn variable_label(lang: &str, variable: &str) -> String {
    let key = variable.replace(['{', '}'], "");
    let lookup = format!("variable.{key}");
    let label = crate::catalog::translate(lang, &lookup);
    if label == lookup { key } else { label.into() }
}
#[wasm_bindgen]
pub fn account_id(value: &str) -> String {
    dota_game_core::players::account(&Value::String(value.into()))
        .map(|n| n.to_string())
        .unwrap_or_default()
}
#[wasm_bindgen]
pub fn country_code(value: &str) -> String {
    let code = value.trim().to_ascii_uppercase();
    if code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase()) {
        code
    } else {
        String::new()
    }
}
#[wasm_bindgen]
pub fn setup_prediction_panels() -> Result<(), JsValue> {
    let doc = doc();
    let Some(source) = doc.query_selector("[data-page=\"predictions\"]")? else {
        return Ok(());
    };
    let Some(grid) = source.parent_element() else {
        return Ok(());
    };
    if doc
        .query_selector("[data-page=\"spectatorPredictions\"]")?
        .is_some()
    {
        return Ok(());
    }
    let clone: Element = source.clone_node_with_deep(true)?.dyn_into()?;
    clone.class_list().remove_1("active-page")?;
    clone.set_attribute("data-page", "spectatorPredictions")?;
    clone.set_attribute("data-prediction-profile", "spectator")?;
    source.set_attribute("data-prediction-profile", "own")?;
    let mut ids = HashMap::new();
    for el in elements(clone.query_selector_all("[id]")?) {
        let old = el.id();
        let mut chars = old.chars();
        let Some(initial) = chars.next() else {
            continue;
        };
        let new = format!("spectator{}{}", initial.to_uppercase(), chars.as_str());
        el.set_id(&new);
        ids.insert(old, new);
    }
    for el in elements(clone.query_selector_all("[aria-controls], [aria-describedby]")?) {
        for attr in ["aria-controls", "aria-describedby"] {
            if let Some(current) = el.get_attribute(attr) {
                let v = current
                    .split_whitespace()
                    .map(|s| ids.get(s).map(String::as_str).unwrap_or(s))
                    .collect::<Vec<_>>()
                    .join(" ");
                el.set_attribute(attr, &v)?;
            }
        }
    }
    if let Some(h) = clone.query_selector("h2")? {
        h.set_text_content(Some("Ставки при просмотре игр"));
    }
    if let Some(grid) = clone.query_selector(".variable-grid")? {
        grid.set_text_content(None);
        let chips: Value = serde_json::from_str(include_str!("spectator-variables.json"))
            .expect("built-in variables");
        for chip in chips.as_array().expect("variable list") {
            let value = chip["variable"].as_str().unwrap_or("");
            let button = doc.create_element("button")?;
            button.set_attribute("type", "button")?;
            button.set_class_name("variable-chip");
            button.set_attribute("data-var", value)?;
            for (tag, text) in [
                ("code", value),
                ("span", chip["label"].as_str().unwrap_or("")),
            ] {
                let el = doc.create_element(tag)?;
                el.set_text_content(Some(text));
                button.append_child(&el)?;
            }
            grid.append_child(&button)?;
        }
    }
    let note = doc.create_element("p")?;
    note.set_class_name("muted spectator-prediction-note");
    note.set_text_content(Some("Отдельные автоставки для режима просмотра чужих игр. Защитные маски в этом режиме не включаются."));
    let next = clone
        .query_selector("details")?
        .and_then(|el| el.next_sibling())
        .or_else(|| clone.first_element_child()?.next_sibling());
    clone.insert_before(&note, next.as_ref())?;
    let intel = doc.create_element("section")?;
    intel.set_class_name("custom-builder spectator-intel-settings");
    intel.set_inner_html(include_str!("spectator-intel.html"));
    let form = clone.query_selector("#spectatorPredictionForm")?;
    clone.insert_before(&intel, form.as_deref())?;
    grid.insert_before(&clone, source.next_sibling().as_ref())?;
    Ok(())
}
#[wasm_bindgen]
pub fn activate_page(requested: &str) -> Result<String, JsValue> {
    let doc = doc();
    let panels = elements(doc.query_selector_all("[data-page]")?).collect::<Vec<_>>();
    let page = if panels
        .iter()
        .any(|el| el.get_attribute("data-page").as_deref() == Some(requested))
    {
        requested
    } else {
        "protection"
    };
    if let Some(storage) = web_sys::window()
        .expect("dashboard window")
        .local_storage()?
    {
        storage.set_item("dsk.activePage", page)?;
    }
    for el in panels {
        el.class_list().toggle_with_force(
            "active-page",
            el.get_attribute("data-page").as_deref() == Some(page),
        )?;
    }
    for tab in elements(doc.query_selector_all("[data-page-target]")?) {
        let active = tab.get_attribute("data-page-target").as_deref() == Some(page);
        tab.class_list().toggle_with_force("active", active)?;
        tab.set_attribute("aria-current", if active { "page" } else { "false" })?;
    }
    Ok(page.into())
}
#[wasm_bindgen]
pub fn translate_tabs(lang: &str) -> Result<(), JsValue> {
    for tab in elements(doc().query_selector_all("[data-page-target]")?) {
        let name = tab.get_attribute("data-page-target").unwrap_or_default();
        let mut chars = name.chars();
        let Some(c) = chars.next() else { continue };
        let key = format!("page{}{}", c.to_uppercase(), chars.as_str());
        let label = crate::catalog::translate(lang, &key);
        if label != key {
            tab.set_text_content(Some(label));
        }
    }
    Ok(())
}
fn remove_text(el: &Element) -> Result<(), JsValue> {
    let children = el.child_nodes();
    for i in (0..children.length()).rev() {
        if let Some(n) = children.item(i)
            && n.node_type() == Node::TEXT_NODE
        {
            el.remove_child(&n)?;
        }
    }
    Ok(())
}
#[wasm_bindgen]
pub fn label_text(el: Option<Element>, text: &str) -> Result<(), JsValue> {
    let Some(el) = el else { return Ok(()) };
    remove_text(&el)?;
    let control = el.query_selector("input, select, textarea")?;
    let checkbox = control.as_ref().is_some_and(|c| {
        el.first_element_child().as_ref() == Some(c)
            && c.matches("input[type=\"checkbox\"]").unwrap_or(false)
    });
    let value = if checkbox {
        format!(" {text}")
    } else {
        text.into()
    };
    let node = doc().create_text_node(&value);
    if let Some(c) = control {
        if checkbox {
            el.insert_before(&node, c.next_sibling().as_ref())?;
        } else {
            el.insert_before(&node, Some(&c))?;
        }
    } else {
        el.insert_before(&node, el.first_child().as_ref())?;
    }
    Ok(())
}
#[wasm_bindgen]
pub fn option_text(el: Option<Element>, value: &str, text: &str) -> Result<(), JsValue> {
    if let Some(el) = el
        && let Some(opt) = el.query_selector(&format!("option[value=\"{value}\"]"))?
    {
        opt.set_text_content(Some(text));
    }
    Ok(())
}
#[wasm_bindgen]
pub fn prefix_text(el: Option<Element>, text: &str) -> Result<(), JsValue> {
    if let Some(el) = el {
        remove_text(&el)?;
        el.insert_before(
            &doc().create_text_node(&format!("{text} ")),
            el.first_child().as_ref(),
        )?;
    }
    Ok(())
}
static BINDINGS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("label-bindings.json")).expect("dashboard label bindings")
});
#[wasm_bindgen]
pub fn translate_block(lang: &str, first_key: &str) -> Result<(), JsValue> {
    let doc = doc();
    for rule in BINDINGS[first_key].as_array().into_iter().flatten() {
        let mut target = doc.query_selector(rule["selector"].as_str().expect("label selector"))?;
        if let Some(selector) = rule["closest"].as_str() {
            target = target.map(|el| el.closest(selector)).transpose()?.flatten();
        }
        if let Some(selector) = rule["child"].as_str() {
            target = target
                .map(|el| el.query_selector(selector))
                .transpose()?
                .flatten();
        }
        if rule["parent"] == true {
            target = target.and_then(|el| el.parent_element());
        }
        let Some(el) = target else { continue };
        let text = crate::catalog::translate(lang, rule["key"].as_str().expect("label key"));
        match rule["kind"].as_str() {
            Some("label") => label_text(Some(el), text)?,
            Some("option") => option_text(Some(el), rule["value"].as_str().unwrap_or(""), text)?,
            Some("prefix") => prefix_text(Some(el), text)?,
            Some("placeholder") => el.set_attribute("placeholder", text)?,
            _ => el.set_text_content(Some(text)),
        }
    }
    Ok(())
}

#[wasm_bindgen]
pub fn controls() -> Result<js_sys::Object, JsValue> {
    let doc = doc();
    let controls = js_sys::Object::new();
    for el in elements(doc.query_selector_all("[id]")?) {
        js_sys::Reflect::set(&controls, &el.id().into(), &el)?;
    }
    for (name, selector) in [
        ("pageTabs", "[data-page-target]"),
        ("pagePanels", "[data-page]"),
        ("streamerGoalCssLabelButtons", "[data-goal-css-label]"),
        ("streamerGoalCssInsertButtons", "[data-goal-css-insert]"),
        ("streamerGoalCssSnippetButtons", "[data-goal-css-snippet]"),
        ("variableChips", ".variable-chip"),
    ] {
        js_sys::Reflect::set(
            &controls,
            &name.into(),
            doc.query_selector_all(selector)?.as_ref(),
        )?;
    }
    Ok(controls)
}
#[wasm_bindgen]
pub fn resource(name: &str) -> Result<JsValue, JsValue> {
    let resources = include_str!("preview-assets.json");
    thread_local! {static DATA:std::cell::OnceCell<JsValue>=const{std::cell::OnceCell::new()};}
    DATA.with(|data| {
        js_sys::Reflect::get(
            data.get_or_init(|| js_sys::JSON::parse(resources).expect("dashboard preview assets")),
            &name.into(),
        )
    })
}
