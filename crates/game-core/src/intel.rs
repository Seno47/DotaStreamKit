//! Aegis ownership, drop/expiry tracking, and the Roshan respawn window.
use crate::{
    events::{clock, holder_key, latest},
    json::{display, metric, number, text, truthy},
    players::{account, legacy_n},
    roster::preferred,
};
use serde_json::{Value, json};

const DURATION: f64 = 300.0;
const EARLIEST: f64 = 480.0;
const LATEST: f64 = 660.0;

fn dead(holder: &Value) -> bool {
    holder["alive"] == false || number(&holder["respawnSeconds"]).is_some_and(|n| n > 0.0)
}

fn find_holder<'a>(aegis: &Value, players: &'a [Value]) -> Option<&'a Value> {
    account(&aegis["accountId"])
        .and_then(|id| players.iter().find(|p| p["accountId"] == id))
        .or_else(|| {
            number(&aegis["slot"])
                .and_then(|s| players.iter().find(|p| p["slot"].as_f64() == Some(s)))
        })
}
fn holder_died(aegis: &Value, holder: Option<&Value>) -> bool {
    holder.is_some_and(|p| {
        dead(p)
            || legacy_n(p.get("deaths"))
                .zip(legacy_n(aegis.get("holderDeaths")))
                .is_some_and(|(a, b)| a > b)
    })
}

fn status(roshan: &Value, now: Option<f64>) -> Option<Value> {
    let now = now?;
    let a = number(&roshan["earliestRespawnAt"])?;
    let b = number(&roshan["latestRespawnAt"])?;
    if now >= b && now >= a {
        return None;
    }
    Some(
        json!({"phase":if now<a{"waiting"}else{"window"},"earliestRemaining":(a-now).max(0.0).ceil(),"latestRemaining":(b-now).ceil()}),
    )
}

/// Advances both timers once. Event fingerprints and expiry tombstones survive reconnects.
pub fn update(previous: &Value, packet: &Value, gsi: &Value, players: &[Value]) -> Value {
    let now = clock(&gsi["clockTime"]);
    let id = preferred([&gsi["activeMatchId"], &gsi["matchId"]]);
    let context = if truthy(&gsi["matchContextKey"]) {
        gsi["matchContextKey"].clone()
    } else if truthy(id) {
        json!(format!("match:{}", display(id)))
    } else {
        Value::Null
    };
    let changed = |a: &Value, b: &Value| truthy(a) && truthy(b) && display(a) != display(b);
    let base = if changed(&previous["contextKey"], &context) || changed(&previous["matchId"], id) {
        &Value::Null
    } else {
        previous
    };
    let (pickup, rosh) = latest(packet, players, now);
    let fresh_pick = pickup.as_ref().filter(|e| {
        e.fresh(
            &base["lastAegisPickupEventKey"],
            &base["aegisPickupSignalActive"],
        )
    });
    let fresh_rosh = rosh
        .as_ref()
        .filter(|e| e.fresh(&base["lastRoshanEventKey"], &base["roshanSignalActive"]));
    let holder = fresh_pick
        .map(|e| &e.holder)
        .or_else(|| {
            players
                .iter()
                .find(|p| p["source"] == "roster" && truthy(&p["hasAegis"]))
        })
        .or_else(|| players.iter().find(|p| truthy(&p["hasAegis"])));
    let mut roshan = base["roshan"].clone();
    let mut aegis = base["aegis"].clone();
    let mut expired = text(&base["expiredAegisHolderKey"]).to_owned();
    let mut absent = !expired.is_empty()
        && (truthy(&base["aegisHolderAbsenceConfirmed"])
            || players
                .iter()
                .find(|p| holder_key(p) == expired && truthy(&p["hasItemData"]))
                .is_some_and(|p| !truthy(&p["hasAegis"])));
    let key = holder.map(holder_key).unwrap_or_default();
    let fresh_time = holder.and_then(|h| metric(&h["pickedAt"]));
    let inferred = !key.is_empty() && !expired.is_empty() && (key != expired || absent);
    let stale = holder.is_some()
        && fresh_pick.is_none()
        && fresh_time.is_none()
        && !key.is_empty()
        && key == expired
        && !absent;
    let killed = fresh_rosh.is_some_and(|e| e.kind == "killed");
    if fresh_rosh.is_some_and(|e| e.kind == "respawned") {
        roshan = Value::Null;
    }
    if let Some(n) = now {
        if killed
            || fresh_pick.is_some()
            || inferred
            || (holder.is_some() && !stale && aegis.is_null() && roshan.is_null())
        {
            let at = if killed {
                fresh_rosh.and_then(|e| e.at).unwrap_or(n)
            } else {
                (n - 5.0).max(0.0)
            };
            roshan =
                json!({"killedAt":at,"earliestRespawnAt":at+EARLIEST,"latestRespawnAt":at+LATEST});
        }
        let prev_holder = find_holder(&aegis, players);
        if let Some(h) = holder {
            let at = if !aegis.is_null() && !key.is_empty() && key == holder_key(&aegis) {
                legacy_n(aegis.get("pickedAt"))
            } else {
                None
            }
            .or(fresh_time)
            .unwrap_or(n);
            let end = (at + DURATION).min(n + DURATION);
            if stale {
                aegis = Value::Null;
            } else if n >= end
                || (fresh_pick.is_none()
                    && (dead(h) || (!aegis.is_null() && holder_died(&aegis, prev_holder))))
            {
                expired = key;
                absent = false;
                aegis = Value::Null;
            } else {
                expired.clear();
                absent = false;
                aegis = json!({"slot":h["slot"],"accountId":h["accountId"],"name":h["name"],"holderDeaths":legacy_n(h.get("deaths")),"holderAlive":h["alive"].as_bool(),
                    "holderRespawnSeconds":legacy_n(h.get("respawnSeconds")),"pickedAt":at,"expiresAt":end});
            }
        } else if !aegis.is_null() {
            let lost =
                prev_holder.is_some_and(|p| truthy(&p["hasItemData"]) && !truthy(&p["hasAegis"]));
            if n >= number(&aegis["expiresAt"]).unwrap_or_default()
                || holder_died(&aegis, prev_holder)
                || lost
            {
                expired = holder_key(&aegis);
                absent = lost;
                aegis = Value::Null;
            }
        }
    }
    json!({"contextKey":context,"matchId":id,"players":players,"notablePlayers":base["notablePlayers"].as_array().cloned().unwrap_or_default(),
        "roshan":roshan,"roshanStatus":status(&roshan,now),"aegis":aegis,"expiredAegisHolderKey":expired,"aegisHolderAbsenceConfirmed":absent,
        "lastAegisPickupEventKey":pickup.as_ref().map(|e|json!(e.key)).unwrap_or_else(||preferred([&base["lastAegisPickupEventKey"]]).clone()),
        "aegisPickupSignalActive":pickup.is_some_and(|e|!e.stable),
        "lastRoshanEventKey":rosh.as_ref().map(|e|json!(e.key)).unwrap_or_else(||preferred([&base["lastRoshanEventKey"]]).clone()),
        "roshanSignalActive":rosh.is_some_and(|e|!e.stable)})
}
