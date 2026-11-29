//! Conversions between browser snapshots and the typed Rust settings, file and rendering modules.
use super::*;
use wasm_bindgen::UnwrapThrowExt;
pub(super) fn translate(language: Value, key: Value) -> Value {
    v(crate::browser::translate(
        &web::text(language),
        &web::text(key),
    ))
}
pub(super) fn language(setting: Value) -> Value {
    v(crate::browser::language(&web::text(setting)))
}
pub(super) fn variable_label(lang: Value, variable: Value) -> Value {
    v(crate::browser::variable_label(
        &web::text(lang),
        &web::text(variable),
    ))
}
pub(super) fn account_id(value: Value) -> Value {
    v(crate::browser::account_id(&web::text(value)))
}
pub(super) fn country_code(value: Value) -> Value {
    v(crate::browser::country_code(&web::text(value)))
}
pub(super) fn setup_prediction_panels() -> Value {
    crate::browser::setup_prediction_panels().unwrap_throw();
    NONE
}
pub(super) fn activate_page(requested: Value) -> Value {
    v(crate::browser::activate_page(&web::text(requested)).unwrap_throw())
}
pub(super) fn translate_tabs(lang: Value) -> Value {
    crate::browser::translate_tabs(&web::text(lang)).unwrap_throw();
    NONE
}
pub(super) fn label_text(el: Value, text: Value) -> Value {
    crate::browser::label_text(el.dyn_into().ok(), &web::text(text)).unwrap_throw();
    NONE
}
pub(super) fn option_text(el: Value, value: Value, text: Value) -> Value {
    crate::browser::option_text(el.dyn_into().ok(), &web::text(value), &web::text(text))
        .unwrap_throw();
    NONE
}
pub(super) fn translate_block(lang: Value, first_key: Value) -> Value {
    crate::browser::translate_block(&web::text(lang), &web::text(first_key)).unwrap_throw();
    NONE
}
pub(super) fn controls() -> Value {
    v(crate::browser::controls().unwrap_throw())
}
pub(super) fn resource(name: Value) -> Value {
    v(crate::browser::resource(&web::text(name)).unwrap_throw())
}
pub(super) fn backup_checks(all: Value) -> Value {
    crate::files::backup_checks(all.is_truthy());
    NONE
}
pub(super) fn export_backup() -> Value {
    promise(async move {
        crate::files::export_backup().await?;
        Ok(NONE)
    })
}
pub(super) fn import_backup() -> Value {
    promise(async move {
        crate::files::import_backup().await?;
        Ok(NONE)
    })
}
pub(super) fn refresh_assets(force: Value) -> Value {
    promise(async move {
        crate::files::refresh_assets(force.is_truthy()).await;
        Ok(NONE)
    })
}
pub(super) fn upload_asset(name: Value, file: Value) -> Value {
    promise(async move {
        crate::files::upload_asset(&web::text(name), file.dyn_into().ok()).await?;
        Ok(NONE)
    })
}
pub(super) fn read_settings(group: Value) -> Value {
    v(crate::forms::read_settings(&web::text(group)))
}
pub(super) fn write_settings(group: Value, settings: Value) -> Value {
    crate::forms::write_settings(&web::text(group), &web::text(settings)).unwrap_throw();
    NONE
}
pub(super) fn draw_goal(root: Value, goal: Value, settings: Value) -> Value {
    crate::goal::draw_goal(root.dyn_into().ok(), &web::text(goal), &web::text(settings))
        .unwrap_throw();
    NONE
}
pub(super) fn subscribe(receive: Value) -> Value {
    v(crate::network::subscribe(receive.unchecked_into()).unwrap_throw())
}
pub(super) fn request(path: Value, body: Value, method: Value) -> Value {
    promise(async move {
        Ok(v(crate::network::request(
            &web::text(path),
            body,
            &web::text(method),
        )
        .await?))
    })
}
pub(super) fn options(select: Value, lang: Value, profile: Value, conditions: Value) -> Value {
    crate::prediction_cards::options(
        select.dyn_into().ok(),
        &web::text(lang),
        &web::text(profile),
        conditions.is_truthy(),
    )
    .unwrap_throw();
    NONE
}
pub(super) fn condition_fields(card: Value) -> Value {
    crate::prediction_cards::condition_fields(card.dyn_into().ok());
    NONE
}
pub(super) fn prediction_cards(
    root: Value,
    select: Value,
    defs: Value,
    lang: Value,
    profile: Value,
    build: Value,
) -> Value {
    crate::prediction_cards::prediction_cards(
        root.unchecked_into(),
        select.unchecked_into(),
        &web::text(defs),
        &web::text(lang),
        &web::text(profile),
        build.is_truthy(),
    )
    .unwrap_throw();
    NONE
}
pub(super) fn prediction_values(root: Value, types: Value, custom: Value) -> Value {
    crate::prediction_cards::prediction_values(
        root.unchecked_into(),
        &web::text(types),
        &web::text(custom),
    )
    .unwrap_throw();
    NONE
}
pub(super) fn collect_predictions(root: Value, defs: Value, custom: Value) -> Value {
    v(crate::prediction_cards::collect_predictions(
        root.unchecked_into(),
        &web::text(defs),
        custom.is_truthy(),
    )
    .unwrap_throw())
}
