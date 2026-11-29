//! Persistent streamer records and stream-session transitions.
use crate::json::{display, entries, number, text, truthy};
use serde_json::{Value, json};

pub(crate) fn string(v: &Value) -> Value {
    if !truthy(v) {
        return Value::Null;
    }
    let s = display(v);
    let s = s.trim();
    json!((!s.is_empty()).then_some(s))
}

pub(crate) fn positive(v: &Value) -> Option<u64> {
    number(v).filter(|n| *n > 0.0).map(|n| n.trunc() as u64)
}

pub(crate) fn integer(v: Option<&Value>, min: i64, max: i64, default: i64) -> i64 {
    v.and_then(|v| if v.is_null() { Some(0.0) } else { number(v) })
        .map_or(default, |n| (n.trunc() as i64).clamp(min, max))
}

fn record(row: &Value, session: bool) -> Value {
    let mut out = json!({"accountId":positive(&row["accountId"]),"wins":integer(row.get("wins"),0,10000,0),"losses":integer(row.get("losses"),0,10000,0),
        "lastMatchId":string(&row["lastMatchId"]),"lastResult":result(&row["lastResult"]),"lastResultAt":string(&row["lastResultAt"])});
    if session {
        out["sessionStartedAt"] = string(&row["sessionStartedAt"]);
    }
    out
}

fn records(v: &Value, session: bool) -> Value {
    let mut out = json!({});
    for (key, row) in entries(v) {
        let fallback = json!(key);
        let id = row
            .get("accountId")
            .filter(|v| !v.is_null())
            .unwrap_or(&fallback);
        if let Some(n) = positive(id).filter(|n| *n > 0) {
            let mut r = record(row, session);
            r["accountId"] = json!(n);
            out[n.to_string()] = r;
        }
    }
    out
}

fn result(v: &Value) -> Value {
    if matches!(text(v), "win" | "lose") {
        v.clone()
    } else {
        Value::Null
    }
}

fn archive_fields(v: &Value) -> Value {
    json!({"wins":v["wins"],"losses":v["losses"],"accountSessions":v["accountSessions"],
        "sessionStartedAt":v["sessionStartedAt"],"sessionStreamId":v["sessionStreamId"],"lastMatchId":v["lastMatchId"],"lastResult":v["lastResult"]})
}

fn previous(v: &Value) -> Value {
    if !v.is_object() && !v.is_array() {
        return Value::Null;
    }
    let mut out = archive_fields(v);
    for k in ["wins", "losses"] {
        out[k] = json!(integer(v.get(k), 0, 10000, 0));
    }
    for k in [
        "sessionStartedAt",
        "sessionStreamId",
        "sessionEndedAt",
        "archivedAt",
        "lastMatchId",
    ] {
        out[k] = string(&v[k]);
    }
    out["accountSessions"] = records(&v["accountSessions"], true);
    out["lastResult"] = result(&v["lastResult"]);
    out
}

/// Migrates saved counters, including profiles created before persistent goal records existed.
pub fn normalize(v: &Value) -> Value {
    let mut out = json!({});
    for k in ["wins", "losses"] {
        out[k] = json!(integer(v.get(k), 0, 10000, 0));
    }
    for k in [
        "sessionStartedAt",
        "sessionStreamId",
        "offlineSince",
        "lastMatchId",
        "lastResultAt",
        "accountRankCheckedAt",
    ] {
        out[k] = string(&v[k]);
    }
    for k in [
        "streamerAccountId",
        "accountRankTier",
        "accountLeaderboardRank",
    ] {
        out[k] = json!(positive(&v[k]));
    }
    out["lastStreamerAccountId"] = json!(positive(
        v.get("lastStreamerAccountId")
            .filter(|v| !v.is_null())
            .unwrap_or(&v["streamerAccountId"])
    ));
    out["lastResult"] = result(&v["lastResult"]);
    out["lastMmrChange"] = json!(number(&v["lastMmrChange"]).unwrap_or_default().trunc() as i64);
    out["accountSessions"] = records(&v["accountSessions"], true);
    out["accountGoalRecords"] = records(
        v.get("accountGoalRecords")
            .filter(|v| !v.is_null())
            .unwrap_or(&v["accountSessions"]),
        false,
    );
    out["previousSession"] = previous(&v["previousSession"]);
    out
}

fn has_session(s: &Value) -> bool {
    ["wins", "losses", "sessionStartedAt", "sessionStreamId"]
        .iter()
        .any(|k| truthy(&s[k]))
        || s["accountSessions"]
            .as_object()
            .is_some_and(|m| !m.is_empty())
}

fn archive(s: &mut Value, end: &Value, now: &str) {
    if has_session(s) {
        let mut prev = archive_fields(s);
        prev["sessionEndedAt"] = end.clone();
        prev["archivedAt"] = json!(now);
        s["previousSession"] = prev;
    }
    for k in ["wins", "losses", "lastMmrChange"] {
        s[k] = json!(0);
    }
    for k in ["lastResult", "lastResultAt"] {
        s[k] = Value::Null;
    }
    s["accountSessions"] = json!({});
    // lastMatchId stays set while Dota continues to emit this match's POST_GAME tick.
}

/// Starts a new stream W-L session, preserving the latest completed match and independent MMR goal.
pub fn reset(v: &Value, now: &str) -> Value {
    let mut s = normalize(v);
    archive(&mut s, &json!(now), now);
    s["sessionStartedAt"] = json!(now);
    s["offlineSince"] = Value::Null;
    json!({"state":s,"changed":true})
}

/// Restores the last archived stream, including its per-account records.
pub fn restore(v: &Value, now: &str) -> Value {
    let mut s = normalize(v);
    if s["previousSession"].is_null() {
        return json!({"state":s,"changed":false});
    }
    let prev = s["previousSession"].take();
    for k in [
        "wins",
        "losses",
        "accountSessions",
        "sessionStartedAt",
        "sessionStreamId",
        "lastMatchId",
        "lastResult",
    ] {
        s[k] = prev[k].clone();
    }
    if !truthy(&s["sessionStartedAt"]) {
        s["sessionStartedAt"] = json!(now);
    }
    s["offlineSince"] = Value::Null;
    json!({"state":s,"changed":true})
}

/// Clears the selected account's persistent goal record.
pub fn reset_goal(v: &Value, id: &Value) -> Value {
    let mut s = normalize(v);
    let id = positive(if id.is_null() {
        &s["streamerAccountId"]
    } else {
        id
    });
    let changed = id.is_some_and(|id| {
        s["accountGoalRecords"]
            .as_object_mut()
            .and_then(|m| m.remove(&id.to_string()))
            .is_some()
    });
    json!({"state":s,"changed":changed})
}

/// Updates the stream session using Twitch's observed status and elapsed offline time in milliseconds.
pub fn presence(v: &Value, online: &Value, now: &str, elapsed: f64, options: &Value) -> Value {
    let mut s = normalize(v);
    let stream = string(&options["streamId"]);
    let grace = if options.is_number() {
        number(options)
    } else {
        options
            .get("graceMs")
            .filter(|v| !v.is_null())
            .map(|v| number(v).unwrap_or(0.0))
    }
    .unwrap_or(60000.0)
    .max(0.0);
    if *online == true {
        let new = truthy(&stream)
            && if truthy(&s["sessionStreamId"]) {
                stream != s["sessionStreamId"]
            } else {
                truthy(&s["offlineSince"]) && has_session(&s)
            };
        if new {
            let end = s
                .get("offlineSince")
                .filter(|v| truthy(v))
                .cloned()
                .unwrap_or(json!(now));
            archive(&mut s, &end, now);
            s["sessionStartedAt"] = json!(now);
            s["sessionStreamId"] = stream;
        } else {
            if !truthy(&s["sessionStartedAt"]) {
                s["sessionStartedAt"] = json!(now);
            }
            if !truthy(&s["sessionStreamId"]) && truthy(&stream) {
                s["sessionStreamId"] = stream;
            }
        }
        s["offlineSince"] = Value::Null;
    } else if *online == false {
        if !truthy(&s["offlineSince"]) {
            s["offlineSince"] = json!(now);
        } else if elapsed.is_finite() && elapsed >= grace && has_session(&s) {
            let end = s["offlineSince"].clone();
            archive(&mut s, &end, now);
            s["sessionStartedAt"] = Value::Null;
            s["sessionStreamId"] = Value::Null;
        }
    }
    json!({"changed":s!=*v,"state":s})
}

/// Applies a result once to its account, persistent goal record, session and configured MMR.
pub fn apply(
    v: &Value,
    config: &Value,
    outcome: &str,
    id: &Value,
    now: &str,
    count_session: bool,
) -> Value {
    let id_text = display(id);
    if !truthy(&config["showStreamerStats"])
        || !matches!(outcome, "win" | "lose")
        || !truthy(id)
        || text(&string(&v["lastMatchId"])) == id_text
    {
        return json!({"state":v,"config":config,"changed":false,"configChanged":false});
    }
    let mut s = normalize(v);
    let mut c = config.clone();
    let counter = if outcome == "win" { "wins" } else { "losses" };
    s["lastMatchId"] = json!(id_text);
    s["lastResult"] = json!(outcome);
    s["lastResultAt"] = json!(now);
    s["lastMmrChange"] = json!(0);
    if count_session {
        if !truthy(&s["sessionStartedAt"]) {
            s["sessionStartedAt"] = json!(now);
        }
        s[counter] = json!(s[counter].as_u64().unwrap_or_default() + 1);
    }
    let account = positive(&s["streamerAccountId"]).filter(|n| *n > 0);
    if let Some(id) = account {
        let key = id.to_string();
        for (target, session) in [("accountSessions", true), ("accountGoalRecords", false)] {
            if session && !count_session {
                continue;
            }
            let mut r = record(&s[target][&key], session);
            if session && !truthy(&r["sessionStartedAt"]) {
                r["sessionStartedAt"] = s["sessionStartedAt"].clone();
            }
            r["accountId"] = json!(id);
            r[counter] = json!(r[counter].as_u64().unwrap_or_default() + 1);
            for k in ["lastMatchId", "lastResult", "lastResultAt"] {
                r[k] = s[k].clone();
            }
            s[target][&key] = r;
        }
    }
    let account_index = account.and_then(|n| {
        c["streamerAccounts"]
            .as_array()?
            .iter()
            .position(|v| display(&v["accountId"]) == n.to_string())
    });
    let old = integer(
        account_index
            .map(|i| &c["streamerAccounts"][i]["mmr"])
            .or_else(|| c.get("streamerMmr")),
        0,
        99999,
        0,
    );
    let mut changed = false;
    if c["autoUpdateStreamerMmr"] != false && old > 0 {
        let k = if outcome == "win" {
            "streamerMmrWinDelta"
        } else {
            "streamerMmrLossDelta"
        };
        let delta = number(&c[k])
            .filter(|n| *n != 0.0)
            .unwrap_or(25.0)
            .trunc()
            .max(0.0);
        let new =
            (old as f64 + if outcome == "win" { delta } else { -delta }).clamp(1.0, 99999.0) as i64;
        if let Some(i) = account_index {
            c["streamerAccounts"][i]["mmr"] = json!(new);
        } else {
            c["streamerMmr"] = json!(new);
        }
        s["lastMmrChange"] = json!(new - old);
        changed = new != old;
    }
    json!({"state":s,"config":c,"changed":true,"configChanged":changed})
}
