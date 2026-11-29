//! JSON bindings for the differential tests against the historical JavaScript implementation.
use crate::{draft, ocr, prediction};
use serde_json::Value;
use wasm_bindgen::prelude::*;

fn parse(input: &str) -> Result<Value, JsError> {
    serde_json::from_str(input).map_err(|e| JsError::new(&e.to_string()))
}

#[wasm_bindgen]
pub fn prediction_result(
    meta: &str,
    gsi: &str,
    match_result: &str,
) -> Result<Option<String>, JsError> {
    Ok(prediction::result(&parse(meta)?, &parse(gsi)?, match_result).map(String::from))
}

#[wasm_bindgen]
pub fn prediction_points(input: &str) -> Result<String, JsError> {
    Ok(serde_json::json!(prediction::points(&parse(input)?)).to_string())
}

#[wasm_bindgen]
pub fn prediction_lock(
    status: &str,
    meta: &str,
    settings: &str,
    clock: &str,
) -> Result<bool, JsError> {
    Ok(prediction::should_lock(
        &serde_json::json!({"status":status}),
        &parse(meta)?,
        &parse(settings)?,
        &parse(clock)?,
    ))
}

#[wasm_bindgen]
pub fn prediction_left(previous: &str, current: &str) -> Result<bool, JsError> {
    Ok(prediction::left_active(&parse(previous)?, &parse(current)?))
}

#[wasm_bindgen]
pub fn prediction_continue(candidate: &str, current: &str) -> Result<bool, JsError> {
    Ok(prediction::continue_left(
        &parse(candidate)?,
        &parse(current)?,
    ))
}

#[wasm_bindgen]
pub fn prediction_compatible(profile: &str, activity: &str) -> bool {
    prediction::compatible(profile, activity)
}

#[wasm_bindgen]
pub fn prediction_creation(meta: &str, options: &str) -> Result<String, JsError> {
    Ok(prediction::creation(&parse(meta)?, &parse(options)?).to_string())
}

#[wasm_bindgen]
pub fn prediction_body(options: &str) -> Result<String, JsError> {
    Ok(prediction::create_body(&parse(options)?).to_string())
}

#[wasm_bindgen]
pub fn draft_counts(payload: &str, player_team: &str, picked: bool) -> Result<String, JsError> {
    Ok(draft::counts(&parse(payload)?, &parse(player_team)?, picked).to_string())
}

#[wasm_bindgen]
pub fn draft_phase(input: &str) -> Result<String, JsError> {
    Ok(draft::phase(&parse(input)?).to_string())
}

#[wasm_bindgen]
pub fn mmr(text: &str) -> Option<u32> {
    ocr::parse_mmr(text)
}

#[wasm_bindgen]
pub fn select_mmr(bright: &str, dim: &str) -> Result<String, JsError> {
    Ok(ocr::select(&parse(bright)?, &parse(dim)?).to_string())
}

#[wasm_bindgen]
pub fn main_menu(gsi: &str, process: &str) -> Result<bool, JsError> {
    Ok(ocr::main_menu(&parse(gsi)?, &parse(process)?))
}

#[wasm_bindgen]
pub fn gsi_snapshot(
    previous: &str,
    packet: &str,
    players: &str,
    streamer: &str,
    account: &str,
    now: &str,
) -> Result<String, JsError> {
    Ok(crate::gsi::snapshot(
        &parse(previous)?,
        &parse(packet)?,
        &parse(players)?,
        &parse(streamer)?,
        &parse(account)?,
        now,
    )
    .to_string())
}

#[wasm_bindgen]
pub fn hero_name(value: &str) -> String {
    crate::heroes::format(&Value::String(value.to_owned()))
}

#[wasm_bindgen]
pub fn protection(
    settings: &str,
    gsi: &str,
    running: &str,
    queue: &str,
    now: f64,
    last_seen: f64,
) -> Result<String, JsError> {
    Ok(crate::protection::update(
        &parse(settings)?,
        &parse(gsi)?,
        &parse(running)?,
        &parse(queue)?,
        now,
        last_seen,
    )
    .to_string())
}

#[wasm_bindgen]
pub fn rank_thresholds() -> String {
    crate::rank::thresholds().to_string()
}

#[wasm_bindgen]
pub fn rank_mmr(v: &str) -> Result<String, JsError> {
    Ok(crate::rank::mmr(&parse(v)?).to_string())
}

#[wasm_bindgen]
pub fn rank_tier(v: &str) -> Result<String, JsError> {
    Ok(crate::rank::tier(&parse(v)?).to_string())
}

#[wasm_bindgen]
pub fn rank_select(v: &str) -> Result<String, JsError> {
    Ok(crate::rank::select(&parse(v)?).to_string())
}

#[wasm_bindgen]
pub fn repair_name(v: &str) -> String {
    crate::stream_settings::repair(v)
}

#[wasm_bindgen]
pub fn stats_settings(v: &str) -> Result<String, JsError> {
    let mut v = parse(v)?;
    crate::stream_settings::normalize(&mut v);
    Ok(v.to_string())
}

#[wasm_bindgen]
pub fn stats_normalize(v: &str) -> Result<String, JsError> {
    Ok(crate::stats::normalize(&parse(v)?).to_string())
}

#[wasm_bindgen]
pub fn stats_reset(v: &str, now: &str) -> Result<String, JsError> {
    Ok(crate::stats::reset(&parse(v)?, now).to_string())
}

#[wasm_bindgen]
pub fn stats_restore(v: &str, now: &str) -> Result<String, JsError> {
    Ok(crate::stats::restore(&parse(v)?, now).to_string())
}

#[wasm_bindgen]
pub fn stats_goal(v: &str, id: &str) -> Result<String, JsError> {
    Ok(crate::stats::reset_goal(&parse(v)?, &parse(id)?).to_string())
}

#[wasm_bindgen]
pub fn stats_presence(
    v: &str,
    online: &str,
    now: &str,
    elapsed: f64,
    opts: &str,
) -> Result<String, JsError> {
    Ok(
        crate::stats::presence(&parse(v)?, &parse(online)?, now, elapsed, &parse(opts)?)
            .to_string(),
    )
}

#[wasm_bindgen]
pub fn stats_apply(
    v: &str,
    config: &str,
    outcome: &str,
    id: &str,
    now: &str,
    count: bool,
) -> Result<String, JsError> {
    Ok(crate::stats::apply(
        &parse(v)?,
        &parse(config)?,
        outcome,
        &parse(id)?,
        now,
        count,
    )
    .to_string())
}

#[wasm_bindgen]
pub fn game_account(v: &str) -> Result<Option<u32>, JsError> {
    Ok(crate::players::account(&parse(v)?))
}

#[wasm_bindgen]
pub fn game_players(v: &str) -> Result<String, JsError> {
    Ok(serde_json::json!(crate::players::collect(&parse(v)?)).to_string())
}

#[wasm_bindgen]
pub fn game_notable(v: &str, ranks: &str, custom: &str) -> Result<String, JsError> {
    Ok(serde_json::json!(crate::players::notable(
        &parse(v)?,
        &parse(ranks)?,
        &parse(custom)?
    ))
    .to_string())
}

#[wasm_bindgen]
pub fn game_intel(prev: &str, packet: &str, gsi: &str, players: &str) -> Result<String, JsError> {
    let players = parse(players)?;
    Ok(crate::intel::update(
        &parse(prev)?,
        &parse(packet)?,
        &parse(gsi)?,
        players.as_array().map(Vec::as_slice).unwrap_or_default(),
    )
    .to_string())
}

#[wasm_bindgen]
pub fn public_stats(stats: &str, settings: &str, online: &str) -> Result<String, JsError> {
    Ok(crate::summary::streamer(&parse(stats)?, &parse(settings)?, &parse(online)?).to_string())
}

#[wasm_bindgen]
pub fn prediction_template(input: &str, rng: &js_sys::Function) -> Result<String, JsError> {
    let v = parse(input)?;
    Ok(crate::template::draft(
        &v["overrides"],
        &v["settings"],
        v["profile"].as_str().unwrap_or("own"),
        &v["gsi"],
        &v["players"],
        &v["fallback"],
        || {
            rng.call0(&JsValue::UNDEFINED)
                .ok()
                .and_then(|n| n.as_f64())
                .unwrap_or(0.5)
        },
    )
    .to_string())
}

#[wasm_bindgen]
pub fn config_section(
    name: &str,
    input: &str,
    defaults: &str,
    windows: bool,
    timestamp: f64,
) -> Result<String, JsError> {
    let mut v = parse(input)?;
    crate::config::section(name, &mut v, &parse(defaults)?, windows, timestamp as u64);
    Ok(v.to_string())
}

#[wasm_bindgen]
pub fn prediction_ownership(gsi: &str, profile: &str) -> Result<String, JsError> {
    Ok(crate::automation::context(&parse(gsi)?, profile))
}
#[wasm_bindgen]
pub fn prediction_context_compatible(
    gsi: &str,
    profile: &str,
    expected: &str,
) -> Result<bool, JsError> {
    Ok(crate::automation::compatible_key(
        expected,
        &parse(gsi)?,
        profile,
    ))
}
#[wasm_bindgen]
pub fn prediction_eligible(gsi: &str, profile: &str) -> Result<bool, JsError> {
    Ok(crate::automation::eligible(&parse(gsi)?, profile))
}
#[wasm_bindgen]
pub fn prediction_matches(meta: &str, id: &str, gsi: &str) -> Result<bool, JsError> {
    Ok(crate::automation::matches(
        &parse(meta)?,
        &parse(id)?,
        &parse(gsi)?,
    ))
}
#[wasm_bindgen]
pub fn prediction_cancel_candidate(
    meta: &str,
    id: &str,
    cfg: &str,
    previous: &str,
    gsi: &str,
) -> Result<String, JsError> {
    Ok(crate::automation::cancel(
        &parse(meta)?,
        &parse(id)?,
        &parse(cfg)?,
        &parse(previous)?,
        &parse(gsi)?,
    )
    .to_string())
}
