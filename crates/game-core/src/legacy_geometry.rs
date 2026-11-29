//! Upgrade known historical OBS layouts while preserving customized geometry.
use crate::json::{number, truthy};
use serde_json::{Value, json};

fn dimensions(v: &Value, expected: &[(&str, i32)]) -> bool {
    expected
        .iter()
        .all(|(k, n)| number(&v[*k]) == Some(f64::from(*n)))
}
fn fields_match(v: &Value, other: &Value, keys: &[&str]) -> bool {
    keys.iter().all(|k| v[*k] == other[*k])
}
fn reset(v: &mut Value, defaults: &Value, key: &str) {
    v[key] = defaults[key].clone();
}
fn remove(v: &mut Value, key: &str) {
    if let Some(o) = v.as_object_mut() {
        o.remove(key);
    }
}

pub fn migrate(p: &mut Value, d: &Value) {
    if !p.is_object() {
        *p = d.clone();
        return;
    }
    let top = &p["topBarBox"];
    let split = &p["topBarBoxes"];
    let old_single = [[485, 0, 950, 86], [0, 0, 1920, 124]].iter().any(|r| {
        ["left", "top", "width", "height"]
            .iter()
            .zip(r)
            .all(|(k, n)| top[*k] == *n)
    });
    let old_split = (split[0]["left"] == 0
        && split[0]["width"] == 780
        && split[1]["left"] == 1080
        && split[1]["width"] == 840)
        || (split[0]["left"] == "0%" && split[1]["left"] == "57%");
    let current = p["topBarSlots"].as_array().is_some_and(|slots| {
        slots.len() == 10
            && slots.iter().enumerate().all(|(i, s)| {
                fields_match(
                    s,
                    &d["topBarSlots"][i],
                    &["left", "top", "width", "height", "asset"],
                )
            })
    });
    if old_single || old_split || !current {
        reset(p, d, "topBarSlots");
        remove(p, "topBarBox");
        remove(p, "topBarBoxes");
    }
    if !p["matchIntelSlots"]
        .as_array()
        .is_some_and(|s| s.len() == 10)
    {
        reset(p, d, "matchIntelSlots");
    }
    if ["width", "height"]
        .iter()
        .any(|k| !number(&p["referenceSize"][*k]).is_some_and(|n| n > 0.))
    {
        reset(p, d, "referenceSize");
    }

    for (key, values) in [
        ("minimapSize", &["normal", "large"][..]),
        ("draftHideMode", &["all", "streamer_team"][..]),
        ("minimapSide", &["left", "right"][..]),
        ("minimapStyle", &["realistic", "simple", "empty"][..]),
        ("queueMode", &["partial", "full"][..]),
    ] {
        if !p[key].as_str().is_some_and(|s| values.contains(&s)) {
            reset(p, d, key);
        }
    }
    if !number(&p["minimapOpacity"]).is_some_and(|n| n >= 0.8) {
        reset(p, d, "minimapOpacity");
    }
    if !truthy(&p["minimapBoxes"]) {
        reset(p, d, "minimapBoxes");
        if number(&p["minimapBox"]["width"]).is_some_and(|n| n >= 300.) {
            p["minimapBoxes"]["large"] = p["minimapBox"].clone();
        }
    }
    if truthy(&p["minimapBox"]) {
        remove(p, "minimapBox");
    }
    if dimensions(
        &p["minimapBoxes"]["normal"],
        &[("left", 8), ("bottom", 8), ("width", 264), ("height", 264)],
    ) {
        p["minimapBoxes"]["normal"] = d["minimapBoxes"]["normal"].clone();
    }
    if ["normal", "large"].iter().any(|k| {
        !fields_match(
            &p["minimapContentAreas"][*k],
            &d["minimapContentAreas"][*k],
            &["top", "width"],
        )
    }) {
        reset(p, d, "minimapContentAreas");
    }
    let parts = &p["draftMaskParts"];
    if !parts.as_array().is_some_and(|s| s.len() == 4)
        || dimensions(
            &parts[0],
            &[("left", 0), ("top", 178), ("width", 1920), ("height", 692)],
        )
        || (dimensions(&parts[1], &[("left", 0), ("top", 870), ("width", 1234)])
            && dimensions(&parts[2], &[("left", 1720), ("top", 870)]))
    {
        reset(p, d, "draftMaskParts");
    }
    if p["queueAutoModeVersion"] != 2 {
        if matches!(p["queueAutoMode"].as_str(), Some("search" | "always")) {
            p["queueAutoMode"] = json!("menu_search");
        }
        p["queueAutoModeVersion"] = json!(2);
    }
    if !matches!(p["queueAutoMode"].as_str(), Some("search" | "menu_search")) {
        reset(p, d, "queueAutoMode");
    }
    if !number(&p["queueProfileRight"]).is_some_and(|v| v >= 0.) {
        reset(p, d, "queueProfileRight");
    }
    if truthy(&p["queueMaskParts"]) {
        remove(p, "queueMaskParts");
    }
    if ["left", "width"]
        .iter()
        .any(|k| number(&p["queueChatBox"][*k]).is_none())
    {
        reset(p, d, "queueChatBox");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_retired_layouts_but_keeps_custom_boxes() {
        let doc: Value =
            serde_json::from_str(include_str!("../../../src/default-config.json")).unwrap();
        let d = &doc["protection"];
        let mut p = d.clone();
        p["draftMaskParts"][0] = json!({"left":0,"top":"178","width":1920,"height":692});
        p["queueAutoModeVersion"] = json!(1);
        p["queueAutoMode"] = json!("search");
        p["topBarBoxes"] = json!([{"left":"0%"},{"left":"57%"}]);
        p["minimapBoxes"]["large"] = json!({"left":7,"width":333});
        p["minimapBoxes"]["normal"] = json!({"left":"8","bottom":8,"width":264,"height":264});
        migrate(&mut p, d);
        assert_eq!(p["draftMaskParts"], d["draftMaskParts"]);
        assert_eq!(p["queueAutoMode"], "menu_search");
        assert_eq!(p["minimapBoxes"]["normal"], d["minimapBoxes"]["normal"]);
        assert_eq!(p["minimapBoxes"]["large"]["left"], 7);
        assert!(p.get("topBarBoxes").is_none());
        let first = p.clone();
        migrate(&mut p, d);
        assert_eq!(p, first);
    }
}
