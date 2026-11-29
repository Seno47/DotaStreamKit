//! Predictions in the local dashboard.
use super::*;
pub(super) fn render_prediction(prediction: Value, publication: Value) -> Value {
    let targets = list(&[
        control("activePrediction"),
        control("spectatorActivePrediction"),
    ])
    .invoke("filter", &[builtin("Boolean")]);
    if !(prediction.is_truthy()) {
        targets.each(|target, _| {
            target.put("textContent", t(v("noActivePrediction")));
            NONE
        });
        return NONE;
    }
    let outcomes = prediction
        .prop("outcomes")
        .map_items(|item, _| {
            v(format!(
                "{}: {}",
                web::text(item.prop("title")),
                web::text(item.prop("channelPoints").or_value(|| v(0)))
            ))
        })
        .invoke("join", &[v(" | ")]);
    let type_ = if (prediction.prop("type")).is_truthy() {
        v(format!(" [{}]", web::text(prediction.prop("type"))))
    } else {
        v("")
    };
    let profile = if prediction.prop("profile") == v("spectator") {
        v(format!(" / {}", web::text(t(v("spectatorProfileShort")))))
    } else {
        v("")
    };
    let due = publication.prop("dueAt");
    let scheduled = if due.is_truthy() {
        let time = construct("Date", &[due]).invoke("toLocaleTimeString", &[read!(current_lang)]);
        format!(
            " · {} {}",
            web::text(t(v("delayedResult"))),
            web::text(time)
        )
    } else {
        String::new()
    };
    targets.each(|target, _| {
        target.put(
            "textContent",
            v(format!(
                "{}{}{} ({}) {}{scheduled}",
                web::text(prediction.prop("title")),
                web::text(type_.clone()),
                web::text(profile.clone()),
                web::text(prediction.prop("status")),
                web::text(outcomes.clone())
            )),
        );
        NONE
    });
    NONE
}

/// The spectator panel is cloned once at startup. Both editors keep stable control handles
/// while their shared definitions change as the user saves custom predictions.
pub(super) fn prediction_editor(profile: Value) -> Value {
    use std::cell::OnceCell;
    thread_local! { static EDITORS: [OnceCell<Value>;2] = const { [OnceCell::new(), OnceCell::new()] }; }
    let spectator = profile.as_string().as_deref() == Some("spectator");
    EDITORS.with(|editors| {
        editors[usize::from(spectator)]
            .get_or_init(|| {
                let name = if spectator { "spectator" } else { "own" };
                let key = if spectator {
                    "spectatorPredictions"
                } else {
                    "predictions"
                };
                let editor = record([
                    ("profile", v(name)),
                    ("configKey", v(key)),
                    ("state", read!(prediction_editor_states).prop(name)),
                ]);
                for (field, id) in [
                    ("form", "predictionForm"),
                    ("typeForm", "predictionTypeForm"),
                    ("predictionWindow", "predictionWindow"),
                    ("autoLockAtGameStart", "autoLockAtGameStart"),
                    ("autoLockAtGameSecondsWrap", "autoLockAtGameSecondsWrap"),
                    ("autoLockAtGameSeconds", "autoLockAtGameSeconds"),
                    ("autoLockAtGameSecondsHint", "autoLockAtGameSecondsHint"),
                    ("autoCreate", "autoCreate"),
                    ("forceStreamOnline", "forceStreamOnline"),
                    ("forceStreamOnlineHint", "forceStreamOnlineHint"),
                    ("autoResolve", "autoResolve"),
                    ("cancelUncontestedPrediction", "cancelUncontestedPrediction"),
                    ("cancelUncontestedHint", "cancelUncontestedHint"),
                    ("autoCancelInvalidGame", "autoCancelInvalidGame"),
                    ("selectionMode", "predictionSelectionMode"),
                    ("selectedType", "selectedPredictionType"),
                    ("selectedTypeWrap", "selectedPredictionTypeWrap"),
                    ("typesRoot", "predictionTypes"),
                    ("customForm", "customPredictionForm"),
                    ("customName", "customPredictionName"),
                    ("customCondition", "customPredictionCondition"),
                    ("customMetric", "customPredictionMetric"),
                    ("customMin", "customPredictionMin"),
                    ("customMax", "customPredictionMax"),
                    ("customMinMinute", "customPredictionMinMinute"),
                    ("customMaxMinute", "customPredictionMaxMinute"),
                    ("customTitle", "customPredictionTitle"),
                    ("customYes", "customPredictionYes"),
                    ("customNo", "customPredictionNo"),
                ] {
                    let control_id = if spectator {
                        let mut chars = id.chars();
                        format!(
                            "spectator{}{}",
                            chars.next().unwrap().to_ascii_uppercase(),
                            chars.as_str()
                        )
                    } else {
                        id.to_owned()
                    };
                    editor.put(field, control(&control_id));
                }
                editor
            })
            .clone()
    })
}

pub(super) fn prediction_profile_from_element(element: Value) -> Value {
    if (element.invoke("closest", &[v("[data-page=\"spectatorPredictions\"]")])).is_truthy() {
        v("spectator")
    } else {
        v("own")
    }
}

pub(super) fn prediction_profiles() -> Value {
    list(&[v("own"), v("spectator")])
}

pub(super) fn update_prediction_auto_lock_visibility(ctx: Value) -> Value {
    let hidden = v(ctx.prop("autoLockAtGameStart").prop("checked") != v(true));
    ctx.prop("autoLockAtGameStart").invoke(
        "setAttribute",
        &[v("aria-expanded"), v(web::text(v(!(hidden.is_truthy()))))],
    );
    if (ctx.prop("autoLockAtGameSecondsWrap")).is_truthy() {
        ctx.prop("autoLockAtGameSecondsWrap")
            .put("hidden", hidden.clone());
    }
    if (ctx.prop("autoLockAtGameSecondsHint")).is_truthy() {
        ctx.prop("autoLockAtGameSecondsHint")
            .put("hidden", hidden.clone());
    }
    NONE
}

pub(super) fn build_prediction_type_controls(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    bindings::prediction_cards(
        ctx.prop("typesRoot"),
        ctx.prop("selectedType"),
        builtin("JSON").invoke("stringify", &[ctx.prop("state").prop("defs")]),
        read!(current_lang),
        profile.clone(),
        v(true),
    );
    NONE
}

pub(super) fn sync_prediction_type_definitions(predictions: Value, profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    let custom_defs = predictions
        .prop("customTemplates")
        .or_value(|| list(&[]))
        .map_items(|template, _| {
            record([
                ("type", template.prop("id")),
                (
                    "label",
                    template
                        .prop("label")
                        .or_value(|| template.prop("titleTemplate"))
                        .or_value(|| template.prop("id")),
                ),
                ("descriptionKey", v("descCustom")),
                (
                    "ranges",
                    list(&[v("min"), v("max"), v("minMinute"), v("maxMinute")]),
                ),
                ("custom", v(true)),
                ("savedCustom", v(true)),
            ])
        });
    let key = custom_defs
        .map_items(|def, _| {
            v(format!(
                "{}:{}",
                web::text(def.prop("type")),
                web::text(def.prop("label"))
            ))
        })
        .invoke("join", &[v("|")]);
    if key == ctx.prop("state").prop("controlKey") {
        return NONE;
    }
    ctx.prop("state").put("controlKey", key.clone());
    let builtins = if ctx.prop("profile") == v("spectator") {
        read!(spectator_builtin_prediction_type_defs)
    } else {
        read!(builtin_prediction_type_defs)
    };
    ctx.prop("state").put("defs", {
        let mut entries = Vec::new();
        entries.extend(web::items(&builtins.clone()));
        entries.extend(web::items(&custom_defs.clone()));
        list(&entries)
    });
    build_prediction_type_controls(profile.clone());
    NONE
}

pub(super) fn apply_prediction_type_language(profile: Value) -> Value {
    let profile = profile.default_arg(|| NULL);
    for p in web::items(
        &(if profile.is_truthy() {
            list(std::slice::from_ref(&profile))
        } else {
            prediction_profiles()
        }),
    ) {
        {
            let ctx = prediction_editor(p.clone());
            bindings::prediction_cards(
                ctx.prop("typesRoot"),
                ctx.prop("selectedType"),
                builtin("JSON").invoke("stringify", &[ctx.prop("state").prop("defs")]),
                read!(current_lang),
                p.clone(),
                v(false),
            );
        }
    }
    NONE
}

pub(super) fn render_prediction_types(types: Value, profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    bindings::prediction_values(
        ctx.prop("typesRoot"),
        builtin("JSON").invoke("stringify", &[types.clone().or_value(object)]),
        builtin("JSON").invoke(
            "stringify",
            &[read!(snapshot)
                .prop("config")
                .prop(ctx.prop("configKey"))
                .prop("customTemplates")
                .or_value(|| list(&[]))],
        ),
    );
    NONE
}

pub(super) fn collect_prediction_types(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    builtin("JSON").invoke(
        "parse",
        &[bindings::collect_predictions(
            ctx.prop("typesRoot"),
            builtin("JSON").invoke("stringify", &[ctx.prop("state").prop("defs")]),
            v(false),
        )],
    )
}

pub(super) fn collect_custom_prediction_templates(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    builtin("JSON").invoke(
        "parse",
        &[bindings::collect_predictions(
            ctx.prop("typesRoot"),
            builtin("JSON").invoke("stringify", &[ctx.prop("state").prop("defs")]),
            v(true),
        )],
    )
}

pub(super) fn remove_custom_template(type_: Value, profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    if !((builtin("confirm").call(&[t(v("confirmDeleteTemplate"))])).is_truthy()) {
        return NONE;
    }
    let ctx = prediction_editor(profile.clone());
    let config = prediction_config_from_form(profile.clone());
    config.put(
        "customTemplates",
        config
            .prop("customTemplates")
            .filter_items(|template, _| v(template.prop("id") != type_)),
    );
    if config.prop("selectedType") == type_ {
        config.put("selectedType", v("win_loss"));
    }
    api(
        v("/api/config"),
        object().with(ctx.prop("configKey"), config.clone()),
        NONE,
    )
    .alert_on_error();
    NONE
}

pub(super) fn get_type_field(card: Value, field: Value) -> Value {
    let input = card.invoke(
        "querySelector",
        &[v(format!("[data-field=\"{}\"]", web::text(field.clone())))],
    );
    if !(input.is_truthy()) {
        return NULL;
    }
    if input.prop("type") == v("checkbox") {
        input.prop("checked")
    } else {
        input.prop("value")
    }
}

pub(super) fn render_prediction_type_previews(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    for def in web::items(&ctx.prop("state").prop("defs")) {
        {
            let card = ctx.prop("typesRoot").invoke(
                "querySelector",
                &[v(format!(
                    "[data-type=\"{}\"]",
                    web::text(def.prop("type"))
                ))],
            );
            if !(card.is_truthy()) {
                continue;
            }
            let type_config = type_config_from_card(card.clone());
            let template = type_config
                .prop("titleTemplate")
                .or_value(|| v("{hero}: {target}+?"));
            let yes_title = type_config.prop("yesTitle").or_value(|| t(v("yes")));
            let no_title = type_config.prop("noTitle").or_value(|| t(v("no")));
            let title = card.invoke("querySelector", &[v("[data-preview-title]")]);
            let yes = card.invoke("querySelector", &[v("[data-preview-yes]")]);
            let no = card.invoke("querySelector", &[v("[data-preview-no]")]);
            if title.is_truthy() {
                title.put(
                    "textContent",
                    fill_template(template.clone(), type_config.clone()),
                );
            }
            if yes.is_truthy() {
                yes.put("textContent", yes_title.clone());
            }
            if no.is_truthy() {
                no.put("textContent", no_title.clone());
            }
        }
    }
    NONE
}

pub(super) fn render_prediction_type_visibility(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    let selected_mode = v(ctx.prop("selectionMode").prop("value") == v("selected"));
    let selected_type = ctx
        .prop("selectedType")
        .prop("value")
        .or_value(|| v("win_loss"));
    ctx.prop("selectedTypeWrap")
        .put("hidden", v(!(selected_mode.is_truthy())));
    for card in web::items(
        &ctx.prop("typesRoot")
            .invoke("querySelectorAll", &[v(".prediction-type")]),
    ) {
        {
            card.put(
                "hidden",
                selected_mode
                    .clone()
                    .and_value(|| v(card.prop("dataset").prop("type") != selected_type)),
            );
        }
    }
    NONE
}

pub(super) fn type_config_from_card(card: Value) -> Value {
    record([
        (
            "condition",
            v(web::text(
                get_type_field(card.clone(), v("condition"))
                    .or_value(|| v("game_duration_at_least")),
            )),
        ),
        (
            "metric",
            v(web::text(
                get_type_field(card.clone(), v("metric")).or_value(|| v("clock_minutes")),
            )),
        ),
        (
            "titleTemplate",
            v(web::text(
                get_type_field(card.clone(), v("titleTemplate")).or_value(|| v("")),
            ))
            .invoke("trim", &[]),
        ),
        (
            "yesTitle",
            v(web::text(
                get_type_field(card.clone(), v("yesTitle")).or_value(|| v("")),
            ))
            .invoke("trim", &[]),
        ),
        (
            "noTitle",
            v(web::text(
                get_type_field(card.clone(), v("noTitle")).or_value(|| v("")),
            ))
            .invoke("trim", &[]),
        ),
        (
            "min",
            v(get_type_field(card.clone(), v("min"))
                .or_value(|| v(0))
                .unchecked_into_f64()),
        ),
        (
            "max",
            v(get_type_field(card.clone(), v("max"))
                .or_value(|| v(0))
                .unchecked_into_f64()),
        ),
        (
            "minMinute",
            v(get_type_field(card.clone(), v("minMinute"))
                .or_value(|| v(10))
                .unchecked_into_f64()),
        ),
        (
            "maxMinute",
            v(get_type_field(card.clone(), v("maxMinute"))
                .or_value(|| v(10))
                .unchecked_into_f64()),
        ),
    ])
}

pub(super) fn update_custom_condition_field_visibility(card: Value) -> Value {
    bindings::condition_fields(card.clone());
    NONE
}

pub(super) fn custom_template_from_builder(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    let label = ctx
        .prop("customName")
        .prop("value")
        .invoke("trim", &[])
        .or_value(|| ctx.prop("customTitle").prop("value").invoke("trim", &[]))
        .or_value(|| t(v("typeCustom")));
    let min = v(ctx
        .prop("customMin")
        .prop("value")
        .or_value(|| v(0))
        .unchecked_into_f64());
    let min_minute = v(ctx
        .prop("customMinMinute")
        .prop("value")
        .or_value(|| v(40))
        .unchecked_into_f64());
    record([
        (
            "id",
            v(format!(
                "custom_{}",
                web::text(
                    builtin("Date")
                        .invoke("now", &[])
                        .invoke("toString", &[v(36)])
                )
            )),
        ),
        ("label", label.clone()),
        ("enabled", v(true)),
        ("weight", v(1)),
        (
            "condition",
            ctx.prop("customCondition")
                .prop("value")
                .or_value(|| v("game_duration_at_least")),
        ),
        (
            "metric",
            ctx.prop("customMetric")
                .prop("value")
                .or_value(|| v("clock_minutes")),
        ),
        ("min", min.clone()),
        (
            "max",
            v(ctx
                .prop("customMax")
                .prop("value")
                .or_value(|| min.clone())
                .unchecked_into_f64()),
        ),
        ("minMinute", min_minute.clone()),
        (
            "maxMinute",
            v(ctx
                .prop("customMaxMinute")
                .prop("value")
                .or_value(|| min_minute.clone())
                .unchecked_into_f64()),
        ),
        (
            "titleTemplate",
            ctx.prop("customTitle")
                .prop("value")
                .invoke("trim", &[])
                .or_value(|| label.clone()),
        ),
        (
            "yesTitle",
            ctx.prop("customYes")
                .prop("value")
                .invoke("trim", &[])
                .or_value(|| t(v("yes"))),
        ),
        (
            "noTitle",
            ctx.prop("customNo")
                .prop("value")
                .invoke("trim", &[])
                .or_value(|| t(v("no"))),
        ),
    ])
}

pub(super) fn reset_custom_builder(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    ctx.prop("customName").put("value", v(""));
    ctx.prop("customCondition")
        .put("value", v("game_duration_at_least"));
    ctx.prop("customMetric").put("value", v("clock_minutes"));
    ctx.prop("customMin").put("value", v("40"));
    ctx.prop("customMax").put("value", v("40"));
    ctx.prop("customMinMinute").put("value", v("40"));
    ctx.prop("customMaxMinute").put("value", v("40"));
    ctx.prop("customTitle").put(
        "value",
        if read!(current_lang) == v("en") {
            v("Will the game reach {minute}:00?")
        } else {
            v("Продлится ли игра {minute}:00?")
        },
    );
    ctx.prop("customYes").put("value", t(v("yes")));
    ctx.prop("customNo").put("value", t(v("no")));
    update_custom_builder_field_visibility_for_profile(profile.clone());
    NONE
}

pub(super) fn update_custom_builder_field_visibility_for_profile(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    let condition = ctx
        .prop("customCondition")
        .prop("value")
        .or_value(|| v("game_duration_at_least"));
    let is_duration = v(condition == v("game_duration_at_least"));
    let uses_minute = v(condition == v("game_duration_at_least"))
        .or_value(|| v(condition == v("metric_by_minute")));
    ctx.prop("customMetric")
        .invoke("closest", &[v("label")])
        .put("hidden", is_duration.clone());
    ctx.prop("customMin")
        .invoke("closest", &[v("label")])
        .put("hidden", is_duration.clone());
    ctx.prop("customMax")
        .invoke("closest", &[v("label")])
        .put("hidden", is_duration.clone());
    ctx.prop("customMinMinute")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(uses_minute.is_truthy())));
    ctx.prop("customMaxMinute")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(uses_minute.is_truthy())));
    NONE
}

pub(super) fn save_prediction_config(profile: Value) -> Value {
    promise(async move {
        let profile = profile.default_arg(|| v("own"));
        let ctx = prediction_editor(profile.clone());
        builtin("clearTimeout")
            .call(&[read!(prediction_config_save_timers).prop(ctx.prop("profile"))]);
        read!(prediction_config_save_timers).put(ctx.prop("profile"), NULL);
        write!(prediction_config_save_timer, NULL);
        wait(api(
            v("/api/config"),
            object().with(
                ctx.prop("configKey"),
                prediction_config_from_form(ctx.prop("profile")),
            ),
            NONE,
        ))
        .await?;
        Ok(NONE)
    })
}

pub(super) fn schedule_prediction_config_save(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    builtin("clearTimeout").call(&[read!(prediction_config_save_timers).prop(ctx.prop("profile"))]);
    read!(prediction_config_save_timers).put(
        ctx.prop("profile"),
        builtin("setTimeout").call(&[
            {
                let ctx = ctx.clone();
                callback0(move || {
                    save_prediction_config(ctx.prop("profile")).invoke(
                        "catch",
                        &[{
                            callback1(move |error| {
                                builtin("console").invoke(
                                    "error",
                                    &[v("Prediction config autosave failed"), error.clone()],
                                )
                            })
                        }],
                    );
                    NONE
                })
            },
            v(300),
        ]),
    );
    NONE
}

pub(super) fn prediction_config_from_form(profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    let ctx = prediction_editor(profile.clone());
    let auto_lock_at_game_seconds = builtin("Math").invoke(
        "max",
        &[
            v(1),
            v(ctx
                .prop("autoLockAtGameSeconds")
                .prop("value")
                .unchecked_into_f64())
            .or_value(|| v(60)),
        ],
    );
    record([
        (
            "windowSeconds",
            v(ctx
                .prop("predictionWindow")
                .prop("value")
                .unchecked_into_f64()),
        ),
        (
            "autoLockAtGameSeconds",
            (if (ctx.prop("autoLockAtGameStart").prop("checked")).is_truthy() {
                auto_lock_at_game_seconds.clone()
            } else {
                v(0)
            }),
        ),
        ("autoCreate", ctx.prop("autoCreate").prop("checked")),
        (
            "forceStreamOnline",
            ctx.prop("forceStreamOnline").prop("checked"),
        ),
        ("autoResolve", ctx.prop("autoResolve").prop("checked")),
        (
            "cancelUncontestedPrediction",
            ctx.prop("cancelUncontestedPrediction").prop("checked"),
        ),
        (
            "autoCancelInvalidGame",
            ctx.prop("autoCancelInvalidGame").prop("checked"),
        ),
        ("selectionMode", ctx.prop("selectionMode").prop("value")),
        ("selectedType", ctx.prop("selectedType").prop("value")),
        ("types", collect_prediction_types(ctx.prop("profile"))),
        (
            "customTemplates",
            collect_custom_prediction_templates(ctx.prop("profile")),
        ),
    ])
}
