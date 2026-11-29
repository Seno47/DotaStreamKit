//! Account rank tiers and MMR-derived medals.
use crate::json::{metric, number, text};
use serde_json::{Value, json};

const MEDALS: [(&str, u32, u32); 9] = [
    ("Unranked", 0, 0),
    ("Herald", 0, 154),
    ("Guardian", 770, 154),
    ("Crusader", 1540, 154),
    ("Archon", 2310, 154),
    ("Legend", 3080, 154),
    ("Ancient", 3850, 154),
    ("Divine", 4620, 200),
    ("Immortal", 5620, 0),
];

fn base(index: usize) -> Value {
    let (name, min, step) = MEDALS[index];
    json!({"medal":index,"name":name,"minMmr":min,"starStep":step})
}

/// Returns the thresholds used by the overlay and saved legacy templates.
pub fn thresholds() -> Value {
    json!((0..MEDALS.len()).map(base).collect::<Vec<_>>())
}

/// Chooses the medal and pips for an observed MMR; zero denotes calibration.
pub fn mmr(v: &Value) -> Value {
    let Some(mmr) = metric(v).filter(|n| *n >= 0.0) else {
        return Value::Null;
    };
    if mmr == 0.0 {
        return json!({"medal":"calibration","name":"Calibration","minMmr":0,"starStep":0,"stars":0});
    }
    let index = MEDALS
        .iter()
        .rposition(|(_, min, _)| f64::from(*min) <= mmr)
        .unwrap_or(1);
    let (_, min, step) = MEDALS[index];
    let mut medal = base(index);
    medal["stars"] = json!(if step == 0 {
        0
    } else {
        (((mmr - f64::from(min)) / f64::from(step)).floor() + 1.0).clamp(1.0, 5.0) as u32
    });
    medal
}

/// Decodes a rank tier supplied by OpenDota.
pub fn tier(v: &Value) -> Value {
    let Some(n) = number(v).filter(|n| *n > 0.0) else {
        return Value::Null;
    };
    let index = (n / 10.0).trunc().clamp(1.0, 8.0) as usize;
    let mut medal = base(index);
    medal["stars"] = json!(if index == 8 {
        0
    } else {
        (n % 10.0).trunc().clamp(1.0, 5.0) as u32
    });
    medal
}

/// Chooses the configured rank source, falling back to MMR in automatic mode.
pub fn select(options: &Value) -> Value {
    let account = tier(&options["accountRankTier"]);
    match text(&options["source"]) {
        "account" => account,
        "mmr" => mmr(&options["mmr"]),
        _ if !account.is_null() => account,
        _ => mmr(&options["mmr"]),
    }
}
