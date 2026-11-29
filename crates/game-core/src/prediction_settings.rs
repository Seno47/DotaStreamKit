//! Migration and validation of built-in and user-defined prediction profiles.
use crate::{
    config::{clamp, cut, label, string},
    json::{number, text, truthy},
};
use serde_json::{Value, json};

const METRICS: &[&str] = &[
    "clock_minutes",
    "kills",
    "deaths",
    "assists",
    "last_hits",
    "denies",
    "level",
    "team_kills",
    "team_deaths",
    "team_assists",
    "enemy_kills",
    "enemy_deaths",
    "enemy_assists",
    "total_kills",
    "total_deaths",
    "total_assists",
];
const CONDITIONS: &[&str] = &[
    "game_duration_at_least",
    "metric_reaches_target",
    "metric_by_minute",
];
fn base36(mut n: u64) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push(char::from_digit((n % 36) as u32, 36).unwrap());
        n /= 36;
        if n == 0 {
            break;
        }
    }
    letters.into_iter().rev().collect()
}
fn id(input: &Value, ms: u64, index: usize) -> String {
    let raw = string(input)
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let s = raw.trim_matches('_');
    if s.is_empty() || s == "custom_condition" {
        return format!("custom_{}_{index}", base36(ms));
    }
    cut(
        &if s.starts_with("custom_") {
            s.into()
        } else {
            format!("custom_{s}")
        },
        48,
    )
}
fn one<'a>(v: &Value, valid: &'a [&str]) -> &'a str {
    valid
        .iter()
        .copied()
        .find(|x| *x == text(v))
        .unwrap_or(valid[0])
}
fn custom(row: &Value, ms: u64, i: usize) -> Value {
    let min = clamp(&row["min"], 0, 999);
    let minute = clamp(&row["minMinute"], 1, 180);
    let name = if truthy(&row["label"]) {
        string(&row["label"])
    } else if truthy(&row["titleTemplate"]) {
        string(&row["titleTemplate"])
    } else {
        "Custom prediction".into()
    };
    json!({"id":id(&row["id"],ms,i),"label":cut(&name,60),"enabled":row["enabled"]!=false,"weight":clamp(&row["weight"],1,100),
    "min":min,"max":clamp(&row["max"],min,999),"minMinute":minute,"maxMinute":clamp(&row["maxMinute"],minute,180),
    "condition":one(&row["condition"],CONDITIONS),"metric":one(&row["metric"],METRICS),
    "titleTemplate":label(&row["titleTemplate"],"Custom prediction?",120),"yesTitle":label(&row["yesTitle"],"Да",25),"noTitle":label(&row["noTitle"],"Нет",25)})
}
pub fn normalize(v: &mut Value, default: &Value, ms: u64) {
    if !matches!(text(&v["selectionMode"]), "selected" | "random") {
        v["selectionMode"] = json!("selected")
    }
    for k in [
        "autoCreate",
        "forceStreamOnline",
        "autoResolve",
        "cancelUncontestedPrediction",
    ] {
        v[k] = json!(v[k] == true);
    }
    v["autoCancelInvalidGame"] = json!(v["autoCancelInvalidGame"] != false);
    for (k, min, max) in [
        ("windowSeconds", 30, 1800),
        ("autoLockAtGameSeconds", 0, 3600),
        ("autoCancelDisconnectSeconds", 300, 1800),
    ] {
        let input = v
            .get(k)
            .filter(|x| x.is_null() || number(x).is_some())
            .unwrap_or(&default[k]);
        v[k] = json!(clamp(input, min, max));
    }
    for (k, max) in [("titleTemplate", 120), ("winTitle", 25), ("loseTitle", 25)] {
        v[k] = json!(label(&v[k], text(&default[k]), max));
    }
    let mut types = default["types"].clone();
    for (key, cfg) in types.as_object_mut().into_iter().flatten() {
        if let Some(patch) = v["types"][key].as_object() {
            for (k, value) in patch {
                if !matches!(k.as_str(), "__proto__" | "constructor" | "prototype") {
                    cfg[k] = value.clone();
                }
            }
        }
        cfg["enabled"] = json!(cfg["enabled"] != false);
        cfg["weight"] = json!(clamp(&cfg["weight"], 1, 100));
        if matches!(
            key.as_str(),
            "streamer_kills"
                | "streamer_deaths"
                | "streamer_assists"
                | "last_hits_by_minute"
                | "total_kills_by_minute"
                | "radiant_kills_by_minute"
                | "dire_kills_by_minute"
        ) {
            let min = clamp(&cfg["min"], 0, 999);
            cfg["min"] = json!(min);
            cfg["max"] = json!(clamp(&cfg["max"], min, 999));
        }
        if matches!(
            key.as_str(),
            "no_death_until"
                | "last_hits_by_minute"
                | "game_duration_at_least"
                | "total_kills_by_minute"
                | "radiant_kills_by_minute"
                | "dire_kills_by_minute"
        ) {
            let min = clamp(&cfg["minMinute"], 1, 180);
            cfg["minMinute"] = json!(min);
            cfg["maxMinute"] = json!(clamp(&cfg["maxMinute"], min, 180));
        }
        for (k, fallback, max) in [
            ("titleTemplate", "", 120),
            ("yesTitle", "Да", 25),
            ("noTitle", "Нет", 25),
        ] {
            let d = &default["types"][key][k];
            cfg[k] = json!(label(
                &cfg[k],
                if truthy(d) { text(d) } else { fallback },
                max
            ));
        }
    }
    let templates = v["customTemplates"]
        .as_array()
        .into_iter()
        .flatten()
        .take(30)
        .enumerate()
        .map(|(i, r)| custom(r, ms, i))
        .collect::<Vec<_>>();
    let selected = text(&v["selectedType"]);
    if types.get(selected).is_none() && !templates.iter().any(|r| r["id"] == selected) {
        v["selectedType"] = json!(
            types
                .as_object()
                .and_then(|m| m.keys().next())
                .map(String::as_str)
                .unwrap_or("win_loss")
        );
    }
    v["types"] = types;
    v["customTemplates"] = json!(templates);
}
