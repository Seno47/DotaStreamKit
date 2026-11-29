//! Identifies repeat, stale and un-timestamped Roshan and Aegis signals.
use crate::{
    json::{display, entries, first, metric, number, text, truthy},
    players::{account, account_of, hero_token, player_slot, value},
    roster::preferred,
};
use regex_lite::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

static RESPAWN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(?i)roshan.*(respawn|spawn|alive|up)|(respawn|spawn|alive).*roshan").unwrap()
});
static KILL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(?i)roshan.*(kill|death|dead|slain)|(kill|death|dead|slain).*roshan").unwrap()
});
static PICKUP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)aegis.*pick|pick.*aegis").unwrap());

fn collect(v: &Value, out: &mut Vec<Value>) {
    if let Some(items) = v.as_array() {
        for item in items {
            collect(item, out);
        }
        return;
    }
    if !v.is_object() {
        return;
    }
    if !value(v, &["event_type", "eventType", "type", "name"]).is_null() {
        out.push(v.clone());
        return;
    }
    for (k, item) in entries(v).filter(|(_, v)| v.is_object() || v.is_array()) {
        let mut event = json!({"key":k});
        for (key, v) in entries(item) {
            event[key] = v.clone();
        }
        out.push(event);
    }
}

fn expanded(packet: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    collect(&packet["events"], &mut out);
    collect(&packet["added"]["events"], &mut out);
    for event in &mut out {
        let data = if let Some(s) = event["data"].as_str() {
            serde_json::from_str(s).unwrap_or(Value::Null)
        } else {
            event["data"].clone()
        };
        for (k, v) in entries(&data) {
            event[k] = v.clone();
        }
    }
    out
}

fn event_text(v: &Value, with_data: bool) -> String {
    let mut tokens: Vec<_> = ["event_type", "eventType", "type", "name", "key"]
        .iter()
        .map(|k| &v[k])
        .filter(|v| truthy(v))
        .map(display)
        .collect();
    if with_data && let Some(s) = v["data"].as_str().filter(|s| !s.is_empty()) {
        tokens.push(s.to_string());
    }
    tokens.join(" ")
}

pub(crate) fn holder_key(v: &Value) -> String {
    if let Some(n) = account(&v["accountId"]) {
        return format!("account:{n}");
    }
    if let Some(n) = crate::players::legacy_n(v.get("slot")) {
        return format!("slot:{}", n.trunc());
    }
    String::new()
}

fn event_time(v: &Value) -> Option<f64> {
    first(
        v,
        &["game_time", "gameTime", "clock_time", "clockTime", "time"],
    )
    .and_then(number)
    .map(|n| n.max(0.0))
}

fn identity(
    kind: &str,
    event: &Value,
    description: &str,
    holder: Option<&Value>,
) -> (String, bool) {
    let id = first(event, &["event_id", "eventId", "id", "sequence", "seq"])
        .map(display)
        .unwrap_or_default();
    let time = event_time(event);
    let actor = holder.map(holder_key).unwrap_or_else(|| {
        first(event, &["player_id", "playerId", "accountid", "accountId"])
            .map(display)
            .unwrap_or_default()
    });
    let norm = description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_")
        .to_lowercase();
    let key = format!(
        "{kind}|{norm}|{id}|{}|{actor}",
        time.map(|n| n.to_string()).unwrap_or_default()
    );
    (key, !id.is_empty() || time.is_some())
}

fn event_holder(event: &Value, players: &[Value]) -> Option<Value> {
    let raw = first(
        event,
        &[
            "player_id",
            "playerId",
            "playerid",
            "playerid1",
            "player_slot",
            "playerSlot",
        ],
    )
    .filter(|v| *v != "");
    let side = json!({"team_name":value(event,&["team_name","team","player_team","playerTeam"])});
    let slot = player_slot(raw, &side);
    let actor = account_of(event);
    let hero = hero_token(value(
        event,
        &["hero_name", "heroName", "hero", "hero_id", "heroId"],
    ));
    let player = slot
        .and_then(|n| players.iter().find(|p| p["slot"] == n))
        .or_else(|| actor.and_then(|n| players.iter().find(|p| p["accountId"] == n)))
        .or_else(|| {
            (!hero.is_empty())
                .then(|| players.iter().find(|p| hero_token(&p["hero"]) == hero))
                .flatten()
        });
    if let Some(p) = player {
        return Some(
            json!({"slot":p["slot"],"accountId":preferred([&p["accountId"],&json!(actor)]),"name":p["name"],"source":"event"}),
        );
    }
    Some(json!({"slot":slot?,"accountId":actor,"name":"","source":"event"}))
}

fn signal(v: &Value, re: &Regex, depth: u8) -> bool {
    if depth > 5 || !truthy(v) {
        return false;
    }
    if v.is_object() || v.is_array() {
        return entries(v).any(|(k, v)| re.is_match(&k) || signal(v, re, depth + 1));
    }
    re.is_match(text(v))
}

pub(crate) struct Event {
    pub key: String,
    pub stable: bool,
    pub kind: &'static str,
    pub at: Option<f64>,
    pub holder: Value,
}
impl Event {
    pub fn fresh(&self, previous_key: &Value, was_active: &Value) -> bool {
        text(previous_key) != self.key || (!self.stable && *was_active != true)
    }
}

pub(crate) fn latest(
    packet: &Value,
    players: &[Value],
    clock: Option<f64>,
) -> (Option<Event>, Option<Event>) {
    let mut aegis = None;
    let mut roshan = None;
    for event in expanded(packet).iter().rev() {
        if aegis.is_none() {
            let label = event_text(event, false);
            if PICKUP.is_match(&label)
                && let Some(mut holder) = event_holder(event, players)
            {
                let raw = event_time(event);
                if !clock.zip(raw).is_some_and(|(c, t)| c - t >= 300.0) {
                    let at = raw.filter(|t| clock.is_none_or(|c| *t <= c + 5.0));
                    holder["pickedAt"] = json!(at);
                    let (key, stable) = identity("aegis_pickup", event, &label, Some(&holder));
                    aegis = Some(Event {
                        key,
                        stable,
                        kind: "pickup",
                        at,
                        holder,
                    });
                }
            }
        }
        if roshan.is_none() {
            let label = event_text(event, true);
            let kind = if RESPAWN.is_match(&label) {
                Some("respawned")
            } else if KILL.is_match(&label) {
                Some("killed")
            } else {
                None
            };
            if let Some(kind) = kind {
                let at = event_time(event).filter(|t| clock.is_none_or(|c| *t <= c + 5.0));
                let (key, stable) = identity(&format!("roshan_{kind}"), event, &label, None);
                let stale = clock.zip(at).is_some_and(|(c, t)| c - t > 660.0);
                roshan = Some(Event {
                    key,
                    stable,
                    kind: if stale { "stale" } else { kind },
                    at,
                    holder: Value::Null,
                });
            }
        }
        if roshan.is_some() && aegis.is_some() {
            break;
        }
    }
    if roshan.is_none() {
        let kind = if signal(packet, &KILL, 0) {
            Some("killed")
        } else if signal(packet, &RESPAWN, 0) {
            Some("respawned")
        } else {
            None
        };
        roshan = kind.map(|kind| Event {
            key: format!("roshan_{kind}|signal"),
            stable: false,
            kind,
            at: None,
            holder: Value::Null,
        });
    }
    (aegis, roshan)
}

pub(crate) fn clock(v: &Value) -> Option<f64> {
    metric(v).map(|n| n.max(0.0))
}
