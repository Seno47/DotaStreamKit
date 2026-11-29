//! Team identities and complete-roster statistics. Missing fields are never counted as zero.
use crate::json::{display, entries, first, metric, number, truthy};
use serde_json::{Value, json};

pub(crate) fn preferred<'a>(values: impl IntoIterator<Item = &'a Value>) -> &'a Value {
    values
        .into_iter()
        .find(|v| truthy(v))
        .unwrap_or(&Value::Null)
}

pub(crate) fn side(v: &Value) -> Option<&'static str> {
    let raw = display(v).to_ascii_lowercase();
    if number(v) == Some(2.0) || raw.contains("radiant") || raw.contains("good") || raw == "team2" {
        Some("radiant")
    } else if number(v) == Some(3.0)
        || raw.contains("dire")
        || raw.contains("bad")
        || raw == "team3"
    {
        Some("dire")
    } else {
        None
    }
}

fn roster_team(p: &Value) -> Option<&'static str> {
    side(preferred([&p["team_name"], &p["team"]])).or_else(|| {
        let slot = number(first(p, &["team_slot", "player_slot"])?)?;
        Some(if (5.0..10.0).contains(&slot) || slot >= 128.0 {
            "dire"
        } else {
            "radiant"
        })
    })
}

fn exact_slot(p: &Value, fields: &[&str]) -> Option<u32> {
    let n = number(first(p, fields)?)?;
    (n >= 0.0 && n.fract() == 0.0 && n < 133.0).then_some(n as u32)
}

fn slot(p: &Value, team: Option<&str>) -> Option<u32> {
    match exact_slot(p, &["team_slot", "teamSlot"]) {
        Some(n @ 0..5) => Some(n + if team == Some("dire") { 5 } else { 0 }),
        Some(n @ 5..10) => Some(n),
        _ => match exact_slot(p, &["player_slot", "playerSlot"])? {
            n @ 0..5 => Some(n),
            n @ 128..133 => Some(n - 123),
            _ => None,
        },
    }
}

pub(crate) fn roster(payload: &Value) -> impl Iterator<Item = (String, &Value)> {
    entries(preferred([&payload["allplayers"], &payload["players"]])).filter(|(k, v)| {
        !matches!(k.trim().to_ascii_lowercase().as_str(), "0" | "player0")
            && (v.is_object() || v.is_array())
    })
}

#[derive(Default)]
struct Stats {
    players: usize,
    totals: [f64; 3],
    known: [usize; 3],
}

impl Stats {
    fn add(&mut self, p: &Value) {
        self.players += 1;
        for (i, k) in ["kills", "deaths", "assists"].iter().enumerate() {
            if let Some(n) = metric(&p[k]) {
                self.totals[i] += n;
                self.known[i] += 1;
            }
        }
    }
    fn write(&self, output: &mut Value, prefix: &str, complete: bool) {
        for (i, stat) in ["Kills", "Deaths", "Assists"].iter().enumerate() {
            output[format!("{prefix}{stat}")] = json!(
                (complete && self.players > 0 && self.known[i] == self.players)
                    .then_some(self.totals[i])
            );
        }
    }
}

/// Aggregates each counter only when all five distinct slots and their values are known.
pub fn team_stats(payload: &Value, player_team: Option<&str>) -> Value {
    let mut teams = [Stats::default(), Stats::default()];
    let mut total = Stats::default();
    let mut slots = 0u16;
    for (_, p) in roster(payload) {
        let team = roster_team(p);
        if let Some(s) = slot(p, team) {
            slots |= 1 << s;
        }
        if let Some(t) = team {
            teams[usize::from(t == "dire")].add(p);
        }
        total.add(p);
    }
    let complete = [
        teams[0].players == 5 && slots & 31 == 31,
        teams[1].players == 5 && (slots >> 5) & 31 == 31,
    ];
    let mut out = json!({});
    teams[0].write(&mut out, "radiant", complete[0]);
    teams[1].write(&mut out, "dire", complete[1]);
    let own = usize::from(player_team == Some("dire"));
    teams[own].write(&mut out, "team", player_team.is_some() && complete[own]);
    teams[1 - own].write(
        &mut out,
        "enemy",
        player_team.is_some() && complete[1 - own],
    );
    total.write(&mut out, "total", complete[0] && complete[1]);
    out
}

pub(crate) fn team_name(payload: &Value, players: &Value, team: &str) -> String {
    let map = &payload["map"];
    let draft = &payload["draft"];
    let name_key = format!("{team}_team_name");
    let camel_key = format!("{team}TeamName");
    let roster_name = roster(payload)
        .filter(|(_, p)| roster_team(p) == Some(team))
        .find_map(|(_, p)| {
            [
                "team_display_name",
                "teamDisplayName",
                "team_tag",
                "teamTag",
                "team_clan_name",
                "teamClanName",
            ]
            .iter()
            .map(|k| &p[k])
            .find(|v| truthy(v) && !display(v).trim().is_empty())
        });
    let player_name = players
        .as_array()
        .and_then(|a| a.iter().find(|p| p["team"] == team))
        .map(|p| &p["teamName"]);
    let mut value = [
        &map[&name_key],
        &map[&camel_key],
        &map[format!("{team}_team")],
        &map[team],
        &draft[&name_key],
        &draft[&camel_key],
        roster_name.unwrap_or(&Value::Null),
        player_name.unwrap_or(&Value::Null),
    ]
    .into_iter()
    .find(|v| truthy(v) && !display(v).trim().is_empty())
    .unwrap_or(&Value::Null);
    while value.is_object() {
        value = preferred([
            &value["name"],
            &value["team_name"],
            &value["tag"],
            &value["team_tag"],
        ]);
    }
    let name = if truthy(value) {
        display(value)
    } else {
        String::new()
    };
    let name = name.trim();
    if matches!(
        name.to_ascii_lowercase().as_str(),
        "" | "radiant" | "dire" | "good" | "bad" | "2" | "3"
    ) {
        return if team == "dire" { "Dire" } else { "Radiant" }.into();
    }
    name.chars().take(40).collect()
}
