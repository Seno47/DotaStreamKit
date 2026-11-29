//! Dashboard lifecycle and shared browser state.
use std::cell::RefCell;
use wasm_bindgen::{JsCast, prelude::*};
mod web;
use web::*;
mod bindings;
#[derive(Default)]
struct PanelState {
    streamer_settings_account_lock_ms: Value,
    active_overlay_position_key: Value,
    active_page: Value,
    active_streamer_settings_account_id: Value,
    active_streamer_settings_account_touched_at: Value,
    builtin_prediction_type_defs: Value,
    current_lang: Value,
    current_language_setting: Value,
    editing_notable_player_account_id: Value,
    editing_streamer_account_id: Value,
    els: Value,
    last_template_input: Value,
    latest_update_status: Value,
    overlay_position_keys: Value,
    overlay_position_save_timer: Value,
    overlay_preview_boxes: Value,
    pending_streamer_goal_match_intel: Value,
    prediction_config_save_timer: Value,
    prediction_config_save_timers: Value,
    prediction_editor_states: Value,
    preview_rank_medal_thresholds: Value,
    snapshot: Value,
    spectator_builtin_prediction_type_defs: Value,
    stream: Value,
    streamer_goal_css_snippets: Value,
    streamer_goal_save_revision: Value,
    streamer_goal_style_save_timer: Value,
    streamer_mmr_goal_style_defaults: Value,
    streamer_mmr_goal_templates: Value,
}
thread_local! {static STATE: RefCell<PanelState> = RefCell::default();}
macro_rules! read {
    ($field:ident) => {
        STATE.with_borrow(|s| s.$field.clone())
    };
}
macro_rules! write {
    ($field:ident, $val:expr) => {{
        let next = $val;
        STATE.with_borrow_mut(|s| s.$field = next);
    }};
}
fn control(id: &str) -> Value {
    read!(els).prop(id)
}
mod language;
use language::*;
mod status;
use status::*;
mod predictions;
use predictions::*;
mod templates;
use templates::*;
mod accounts;
use accounts::*;
mod ocr;
use ocr::*;
mod stats;
use stats::*;
mod account_editor;
use account_editor::*;
mod positions;
use positions::*;
mod protection_events;
use protection_events::*;
mod protection;
use protection::*;
mod broadcast;
mod settings;
use settings::*;
mod actions;
use actions::*;
mod initial;
use initial::*;
mod prediction_events;
use prediction_events::*;
mod action_events;
use action_events::*;
/// Attach all form handlers and subscribe to local server snapshots.
#[wasm_bindgen]
pub fn start_dashboard() {
    bind_initialize();
    bind_protection_events();
    bind_protection();
    bind_settings();
    broadcast::bind();
    bind_prediction_events();
    bind_action_events();
}
