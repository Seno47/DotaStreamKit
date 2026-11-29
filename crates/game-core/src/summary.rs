//! Account-specific figures exposed to the dashboard, OBS and backups.
use crate::{
    json::{display, number, truthy},
    rank, stats,
};
use serde_json::{Value, json};

fn integer(v: &Value) -> i64 {
    number(v).unwrap_or(0.0).max(0.0).trunc() as i64
}
fn goal(id: &Value, start: i64, current: i64, target: i64, record: &Value, delta: &Value) -> Value {
    if target == 0 || current == 0 {
        return Value::Null;
    }
    let wins = integer(&record["wins"]);
    let losses = integer(&record["losses"]);
    let total = wins + losses;
    let rate = if total > 0 {
        Some((wins as f64 / total as f64 * 1000.0).round() / 10.0)
    } else {
        None
    };
    let remaining = (target - current).max(0);
    let delta = number(delta)
        .filter(|n| *n != 0.0)
        .unwrap_or(25.0)
        .trunc()
        .max(1.0);
    let progress = if target > start {
        (((current - start) as f64 / (target - start) as f64 * 1000.0).round() / 10.0)
            .clamp(0.0, 100.0)
    } else if current >= target {
        100.0
    } else {
        0.0
    };
    json!({"accountId":id,"startMmr":start,"currentMmr":current,"targetMmr":target,"remainingMmr":remaining,"progress":progress,
        "wins":wins,"losses":losses,"totalMatches":total,"winRate":rate,"requiredWins":(remaining as f64/delta).ceil() as i64})
}
pub fn streamer(raw: &Value, settings: &Value, online: &Value) -> Value {
    let mut out = stats::normalize(raw);
    let accounts = settings["streamerAccounts"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let id = [&out["streamerAccountId"], &out["lastStreamerAccountId"]]
        .into_iter()
        .find(|v| truthy(v))
        .or_else(|| {
            (accounts.len() == 1)
                .then(|| &accounts[0]["accountId"])
                .filter(|v| truthy(v))
        })
        .cloned()
        .unwrap_or_default();
    let key = display(&id);
    let account = accounts
        .iter()
        .find(|v| !id.is_null() && display(&v["accountId"]) == key);
    let account_session = &out["accountSessions"][&key];
    let wins = integer(if id.is_null() {
        &out["wins"]
    } else {
        &account_session["wins"]
    });
    let losses = integer(if id.is_null() {
        &out["losses"]
    } else {
        &account_session["losses"]
    });
    let current = integer(
        account
            .map(|a| &a["mmr"])
            .unwrap_or(&settings["streamerMmr"]),
    );
    let (start, target) = if let Some(a) = account {
        (integer(&a["goalStartMmr"]), integer(&a["goalMmr"]))
    } else if id.is_null() {
        (
            integer(&settings["streamerGoalStartMmr"]),
            integer(&settings["streamerGoalMmr"]),
        )
    } else {
        (0, 0)
    };
    let source = settings["streamerMedalSource"].as_str().unwrap_or("auto");
    let medal = rank::select(
        &json!({"source":source,"accountRankTier":out["accountRankTier"],"mmr":current}),
    );
    out["medal"] = if medal.is_null() {
        Value::Null
    } else {
        json!({"id":medal["medal"],"name":medal["name"],"minMmr":medal["minMmr"],"stars":integer(&medal["stars"]),"source":if source!="mmr" && truthy(&out["accountRankTier"]){"account"}else{"mmr"}})
    };
    out["mmrGoal"] = goal(
        &id,
        start,
        current,
        target,
        &out["accountGoalRecords"][&key],
        &settings["streamerMmrWinDelta"],
    );
    out["wins"] = json!(wins);
    out["losses"] = json!(losses);
    out["currentMmr"] = json!(current);
    out["streamerAccountId"] = id;
    out["effectiveStreamOnline"] = online.clone();
    out
}
