//! Assemble Twitch titles and outcomes using the current roster and saved template weights.
use crate::{
    heroes,
    json::{display, number, truthy},
};
use regex_lite::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

fn first<'a>(v: impl IntoIterator<Item = &'a Value>) -> &'a Value {
    v.into_iter().find(|x| truthy(x)).unwrap_or(&Value::Null)
}
fn string_or(v: &Value, default: &str) -> String {
    if truthy(v) {
        display(v)
    } else {
        default.to_owned()
    }
}
fn cut(s: &str, max: usize) -> String {
    String::from_utf16_lossy(&s.encode_utf16().take(max).collect::<Vec<_>>())
}
fn render(s: &str, v: &Value, max: usize) -> String {
    static VARIABLE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\{([a-zA-Z0-9_]+)\}").unwrap());
    cut(
        &VARIABLE.replace_all(s, |c: &regex_lite::Captures<'_>| {
            if v[&c[1]].is_null() {
                String::new()
            } else {
                display(&v[&c[1]])
            }
        }),
        max,
    )
}
fn interval(a: Option<&Value>, b: Option<&Value>, rng: &mut impl FnMut() -> f64) -> Value {
    let n = |v: Option<&Value>| v.and_then(|v| if v.is_null() { Some(0.0) } else { number(v) });
    let (a, b) = match (n(a), n(b)) {
        (Some(a), Some(b)) => (a, b),
        (Some(v), None) | (None, Some(v)) => (v, v),
        _ => return Value::Null,
    };
    json!((a.min(b) + rng() * ((a - b).abs() + 1.0)).floor() as i64)
}
fn types(settings: &Value) -> Value {
    let mut types = settings
        .get("types")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    for t in settings["customTemplates"].as_array().into_iter().flatten() {
        let Some(id) = t["id"].as_str() else {
            continue;
        };
        let mut item = t.clone();
        item["baseType"] = json!("custom_condition");
        item["label"] = first([&t["label"], &t["titleTemplate"], &t["id"]]).clone();
        types[id] = item;
    }
    types
}
fn select<'a>(settings: &'a Value, options: &'a Value, rng: &mut impl FnMut() -> f64) -> &'a str {
    let selected = settings["selectedType"].as_str().unwrap_or("win_loss");
    if settings["selectionMode"] == "selected" && options[selected]["enabled"] != false {
        return selected;
    }
    let enabled: Vec<_> = options
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| v["enabled"] != false)
        .collect();
    if enabled.is_empty() {
        return options
            .as_object()
            .and_then(|m| m.keys().next())
            .map(String::as_str)
            .unwrap_or("win_loss");
    }
    let weight = |v: &Value| number(&v["weight"]).unwrap_or(1.0).max(1.0);
    let mut roll = rng() * enabled.iter().map(|(_, v)| weight(v)).sum::<f64>();
    for (key, v) in &enabled {
        roll -= weight(v);
        if roll <= 0.0 {
            return key;
        }
    }
    enabled[0].0
}
fn variables(gsi: &Value, players: &Value, kind: &str, target: &Value, minute: &Value) -> Value {
    let radiant = string_or(&gsi["radiantTeamName"], "Radiant");
    let dire = string_or(&gsi["direTeamName"], "Dire");
    let mut vars = json!({"hero":heroes::format(&json!(string_or(first([&gsi["heroName"],&gsi["heroId"]]),"hero"))),"hero_raw":gsi["heroName"].as_str().unwrap_or(""),"hero_id":if truthy(&gsi["heroId"]){gsi["heroId"].clone()}else{json!("")},
        "match_id":if let v=first([&gsi["activeMatchId"],&gsi["matchId"]]) && truthy(v){v.clone()}else{json!("")},
        "radiant_team":radiant,"dire_team":dire,"winning_team":match gsi["winTeam"].as_str(){Some("radiant")=>&radiant,Some("dire")=>&dire,_=>""},
        "target":if target.is_null(){json!("")}else{target.clone()},"minute":if minute.is_null(){json!("")}else{minute.clone()},"type":kind,"team":gsi["playerTeam"].as_str().unwrap_or(""),"clock_minutes":(number(&gsi["clockTime"]).unwrap_or(0.0)/60.0).floor().max(0.0) as i64});
    for (key, field) in [
        ("kills", "kills"),
        ("deaths", "deaths"),
        ("assists", "assists"),
        ("last_hits", "lastHits"),
        ("denies", "denies"),
        ("level", "level"),
    ] {
        vars[key] = gsi
            .get(field)
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(json!(0));
    }
    for scope in ["team", "enemy", "radiant", "dire", "total"] {
        for (metric, suffix) in [
            ("kills", "Kills"),
            ("deaths", "Deaths"),
            ("assists", "Assists"),
        ] {
            vars[format!("{scope}_{metric}")] = gsi
                .get(format!("{scope}{suffix}"))
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or(json!(0));
        }
    }
    for (team, fallback) in [("radiant", "Radiant heroes"), ("dire", "Dire heroes")] {
        let mut roster = players
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["team"] == team)
            .collect::<Vec<_>>();
        roster.sort_by(|a, b| {
            number(&a["slot"])
                .unwrap_or(0.0)
                .total_cmp(&number(&b["slot"]).unwrap_or(0.0))
        });
        let hero = |p: &Value| {
            if truthy(&p["hero"]) {
                heroes::format(&p["hero"])
            } else {
                String::new()
            }
        };
        let names = roster
            .iter()
            .map(|p| hero(p))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        vars[format!("{team}_heroes")] = json!(if names.is_empty() {
            fallback.to_owned()
        } else {
            names
        });
        for i in 1..=5 {
            let player = roster.get(i - 1).copied().unwrap_or(&Value::Null);
            vars[format!("{team}_hero_{i}")] = json!(hero(player));
            vars[format!("{team}_player_{i}")] = json!(string_or(&player["name"], ""));
            vars[format!("{team}_account_{i}")] = if truthy(&player["accountId"]) {
                player["accountId"].clone()
            } else {
                json!("")
            };
        }
    }
    vars
}
pub fn draft(
    over: &Value,
    settings: &Value,
    profile: &str,
    gsi: &Value,
    players: &Value,
    fallback: &Value,
    mut rng: impl FnMut() -> f64,
) -> Value {
    if truthy(&over["title"]) {
        let yes = cut(
            &string_or(first([&over["winTitle"], &settings["winTitle"]]), "Да"),
            25,
        );
        let no = cut(
            &string_or(first([&over["loseTitle"], &settings["loseTitle"]]), "Нет"),
            25,
        );
        let vars = variables(gsi, players, "", &Value::Null, &Value::Null);
        return json!({"title":cut(&display(&over["title"]),45),"yesTitle":yes,"noTitle":no,"meta":{"type":"manual","profile":profile,"variables":vars,"outcomes":{"yesTitle":yes,"noTitle":no}}});
    }
    let options = types(settings);
    let kind = select(settings, &options, &mut rng);
    let cfg = options
        .get(kind)
        .or_else(|| options.as_object()?.values().next())
        .unwrap_or(fallback);
    let target = interval(cfg.get("min"), cfg.get("max"), &mut rng);
    let minute = interval(cfg.get("minMinute"), cfg.get("maxMinute"), &mut rng);
    let vars = variables(gsi, players, kind, &target, &minute);
    let yes = render(&string_or(&cfg["yesTitle"], "Да"), &vars, 25);
    let no = render(&string_or(&cfg["noTitle"], "Нет"), &vars, 25);
    let title = render(
        &string_or(
            first([&cfg["titleTemplate"], &settings["titleTemplate"]]),
            "",
        ),
        &vars,
        45,
    );
    let optional = |key: &str| first([&cfg[key]]).clone();
    json!({"title":title,"yesTitle":yes,"noTitle":no,"meta":{"type":string_or(&cfg["baseType"],kind),"profile":profile,"typeId":kind,"typeLabel":optional("label"),"condition":optional("condition"),"metric":optional("metric"),"target":target,"minute":minute,"deadlineSeconds":minute.as_i64().filter(|v|*v!=0).map(|m|m*60),"variables":vars,"outcomes":{"yesTitle":yes,"noTitle":no}}})
}
