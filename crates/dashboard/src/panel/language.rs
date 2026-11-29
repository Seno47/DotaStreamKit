//! Language in the local dashboard.
use super::*;
pub(super) fn api(path: Value, body: Value, method: Value) -> Value {
    let body = body.default_arg(|| NULL);
    let method = method.default_arg(|| v("POST"));
    bindings::request(path.clone(), body.clone(), method.clone())
}

pub(super) fn set_active_page(page: Value) -> Value {
    write!(active_page, bindings::activate_page(page.clone()));
    NONE
}

pub(super) fn t(key: Value) -> Value {
    bindings::translate(read!(current_lang), key.clone())
}

pub(super) fn variable_label(variable: Value) -> Value {
    bindings::variable_label(read!(current_lang), variable.clone().or_value(|| v("")))
}

pub(super) fn resolve_language(setting: Value) -> Value {
    bindings::language(setting.clone())
}

pub(super) fn apply_language(config: Value) -> Value {
    write!(
        current_language_setting,
        config.prop("ui").prop("language").or_value(|| v("auto"))
    );
    write!(
        current_lang,
        resolve_language(read!(current_language_setting))
    );
    builtin("document")
        .prop("documentElement")
        .put("lang", read!(current_lang));
    if (control("languageSelect")).is_truthy() {
        control("languageSelect").put("value", read!(current_language_setting));
    }
    bindings::translate_block(read!(current_lang), v("languageLabel"));
    render_app_version(
        read!(snapshot).prop("version"),
        read!(snapshot).prop("state").prop("update"),
    );
    let sponsor_link_spans =
        builtin("document").invoke("querySelectorAll", &[v(".sponsor-links span")]);
    if (sponsor_link_spans.prop(v(0))).is_truthy() {
        sponsor_link_spans
            .prop(v(0))
            .put("textContent", t(v("sitePrefix")));
    }
    if (sponsor_link_spans.prop(v(1))).is_truthy() {
        sponsor_link_spans
            .prop(v(1))
            .put("textContent", t(v("botPrefix")));
    }
    bindings::translate_block(read!(current_lang), v("subtitle"));
    set_page_tab_labels();
    bindings::translate_block(read!(current_lang), v("protection"));
    list(&[
        control("streamerWinLossMenuPosition"),
        control("streamerWinLossGamePosition"),
    ])
    .each(|select, _| {
        set_option_text(select.clone(), v("left"), t(v("streamerWinLossLeft")));
        set_option_text(select.clone(), v("right"), t(v("streamerWinLossRight")));
        set_option_text(select.clone(), v("bottom"), t(v("streamerWinLossBottom")));
        set_option_text(select.clone(), v("top"), t(v("streamerWinLossTop")));
        NONE
    });
    bindings::translate_block(read!(current_lang), v("hideStreamerStatsDuringDraft"));
    control("streamerGoalCssLabelButtons").each(|item, _| {
        let key = item.prop("dataset").prop("goalCssLabel");
        if key.is_truthy() {
            item.put("textContent", t(key.clone()));
        }
        NONE
    });
    bindings::translate_block(read!(current_lang), v("streamerMedalSource"));
    control("addStreamerAccount").put(
        "textContent",
        if (read!(editing_streamer_account_id)).is_truthy() {
            t(v("saveStreamerAccount"))
        } else {
            t(v("addStreamerAccount"))
        },
    );
    bindings::translate_block(read!(current_lang), v("cancelStreamerAccountEdit"));
    for key in web::items(&read!(overlay_position_keys)) {
        {
            read!(els)
                .prop(v(format!("{}X", web::text(key.clone()))))
                .invoke("closest", &[v("label")])
                .invoke("querySelector", &[v("span")])
                .invoke(
                    "replaceChildren",
                    &[builtin("document").invoke("createTextNode", &[t(v("overlayPositionX"))])],
                );
            read!(els)
                .prop(v(format!("{}Y", web::text(key.clone()))))
                .invoke("closest", &[v("label")])
                .invoke("querySelector", &[v("span")])
                .invoke(
                    "replaceChildren",
                    &[builtin("document").invoke("createTextNode", &[t(v("overlayPositionY"))])],
                );
        }
    }
    builtin("document")
        .invoke("querySelectorAll", &[v("[data-reset-position]")])
        .each(|button, _| {
            button.put("textContent", t(v("overlayPositionReset")));
            NONE
        });
    bindings::translate_block(read!(current_lang), v("overlayPositionResetAll"));
    control("addNotablePlayer").put(
        "textContent",
        if (read!(editing_notable_player_account_id)).is_truthy() {
            t(v("saveNotablePlayer"))
        } else {
            t(v("addNotablePlayer"))
        },
    );
    bindings::translate_block(read!(current_lang), v("cancelNotablePlayerEdit"));
    let fact_labels = control("autoDraft")
        .invoke("closest", &[v("article")])
        .invoke("querySelectorAll", &[v("dt")]);
    list(&[
        t(v("game")),
        t(v("screen")),
        t(v("hero")),
        t(v("time")),
        t(v("match")),
    ])
    .each(|label, index| {
        if (fact_labels.prop(index.clone())).is_truthy() {
            fact_labels
                .prop(index.clone())
                .put("textContent", label.clone());
        }
        NONE
    });
    bindings::translate_block(read!(current_lang), v("twitchPanel"));
    builtin("document")
        .invoke("querySelector", &[v("a[href=\"/auth/twitch\"]")])
        .put("textContent", t(v("connectTwitch")));
    bindings::translate_block(read!(current_lang), v("disconnect"));
    builtin("document")
        .invoke("querySelectorAll", &[v(".variable-summary span")])
        .each(|item, _| {
            item.put("textContent", t(v("variablesTitle")));
            NONE
        });
    builtin("document")
        .invoke("querySelectorAll", &[v(".variable-guide p")])
        .each(|item, _| {
            item.put("textContent", t(v("variablesHelp")));
            NONE
        });
    builtin("document")
        .invoke("querySelectorAll", &[v(".variable-chip")])
        .each(|chip, _| {
            let span = chip.invoke("querySelector", &[v("span")]);
            if span.is_truthy() {
                span.put(
                    "textContent",
                    variable_label(chip.prop("dataset").prop("var")),
                );
            }
            NONE
        });
    bindings::translate_block(read!(current_lang), v("windowSec"));
    let spectator_article = control("spectatorPredictionForm").invoke("closest", &[v("article")]);
    if spectator_article.is_truthy() {
        set_text(
            spectator_article.invoke("querySelector", &[v("h2")]),
            v("spectatorPredictions"),
        );
        let note = spectator_article.invoke("querySelector", &[v(".spectator-prediction-note")]);
        if note.is_truthy() {
            note.put("textContent", if read!(current_lang) == v("en") {v("Separate automatic bets for spectated games. Stream protection masks stay disabled in this mode.")} else {v("Отдельные автоставки для режима просмотра чужих игр. Защитные маски в этом режиме не включаются.")});
        }
    }
    for profile in web::items(&prediction_profiles()) {
        {
            let ctx = prediction_editor(profile.clone());
            if profile == v("own") {
                continue;
            }
            set_label_text(
                ctx.prop("predictionWindow")
                    .invoke("closest", &[v("label")]),
                t(v("windowSec")),
            );
            set_label_text(
                ctx.prop("autoLockAtGameStart")
                    .invoke("closest", &[v("label")]),
                t(v("autoLockAtGameStart")),
            );
            set_label_text(
                ctx.prop("autoLockAtGameSeconds")
                    .invoke("closest", &[v("label")]),
                t(v("autoLockAtGameSeconds")),
            );
            ctx.prop("autoLockAtGameSecondsHint")
                .put("textContent", t(v("autoLockAtGameSecondsHint")));
            set_label_text(
                ctx.prop("autoCreate").invoke("closest", &[v("label")]),
                t(v("autoCreate")),
            );
            set_label_text(
                ctx.prop("forceStreamOnline")
                    .invoke("closest", &[v("label")]),
                t(v("forceStreamOnline")),
            );
            ctx.prop("forceStreamOnlineHint")
                .put("textContent", t(v("forceStreamOnlineHint")));
            set_label_text(
                ctx.prop("autoResolve").invoke("closest", &[v("label")]),
                t(v("autoResolve")),
            );
            set_label_text(
                ctx.prop("cancelUncontestedPrediction")
                    .invoke("closest", &[v("label")]),
                t(v("cancelUncontestedPrediction")),
            );
            ctx.prop("cancelUncontestedHint")
                .put("textContent", t(v("cancelUncontestedHint")));
            set_label_text(
                ctx.prop("autoCancelInvalidGame")
                    .invoke("closest", &[v("label")]),
                t(v("autoCancelInvalidGame")),
            );
            set_label_text(
                ctx.prop("selectionMode").invoke("closest", &[v("label")]),
                t(v("typeMode")),
            );
            set_option_text(
                ctx.prop("selectionMode"),
                v("selected"),
                t(v("selectedMode")),
            );
            set_option_text(ctx.prop("selectionMode"), v("random"), t(v("randomMode")));
            set_label_text(ctx.prop("selectedTypeWrap"), t(v("selectedType")));
            ctx.prop("typeForm")
                .invoke("querySelector", &[v("button[type=\"submit\"]")])
                .put("textContent", t(v("saveSettings")));
        }
    }
    builtin("document")
        .invoke("querySelectorAll", &[v(".custom-builder h3")])
        .each(|item, _| {
            item.put("textContent", t(v("customBuilderTitle")));
            NONE
        });
    builtin("document")
        .invoke("querySelectorAll", &[v(".custom-builder .section-head p")])
        .each(|item, _| {
            item.put("textContent", t(v("customBuilderHelp")));
            NONE
        });
    for profile in web::items(&prediction_profiles()) {
        {
            let ctx = prediction_editor(profile.clone());
            set_label_text(
                ctx.prop("customName").invoke("closest", &[v("label")]),
                t(v("customName")),
            );
            ctx.prop("customName")
                .put("placeholder", t(v("customNamePlaceholder")));
            set_label_text(
                ctx.prop("customCondition").invoke("closest", &[v("label")]),
                t(v("condition")),
            );
            set_label_text(
                ctx.prop("customMetric").invoke("closest", &[v("label")]),
                t(v("metric")),
            );
            set_label_text(
                ctx.prop("customMin").invoke("closest", &[v("label")]),
                t(v("targetFrom")),
            );
            set_label_text(
                ctx.prop("customMax").invoke("closest", &[v("label")]),
                t(v("targetTo")),
            );
            set_label_text(
                ctx.prop("customMinMinute").invoke("closest", &[v("label")]),
                t(v("minuteFrom")),
            );
            set_label_text(
                ctx.prop("customMaxMinute").invoke("closest", &[v("label")]),
                t(v("minuteTo")),
            );
            set_label_text(
                ctx.prop("customTitle").invoke("closest", &[v("label")]),
                t(v("title")),
            );
            set_label_text(
                ctx.prop("customYes").invoke("closest", &[v("label")]),
                t(v("yesOutcome")),
            );
            set_label_text(
                ctx.prop("customNo").invoke("closest", &[v("label")]),
                t(v("noOutcome")),
            );
            ctx.prop("customForm")
                .invoke("querySelector", &[v("button[type=\"submit\"]")])
                .put("textContent", t(v("saveTemplate")));
            apply_condition_options(ctx.prop("customCondition"));
            apply_metric_options(ctx.prop("customMetric"), profile.clone());
            update_custom_builder_field_visibility_for_profile(profile.clone());
        }
    }
    bindings::translate_block(read!(current_lang), v("create"));
    if (control("spectatorIntelTitle")).is_truthy() {
        control("spectatorIntelTitle").put(
            "textContent",
            if read!(current_lang) == v("en") {
                v("Spectator Match Intel")
            } else {
                v("Match Intel при просмотре")
            },
        );
    }
    if (control("spectatorIntelHelp")).is_truthy() {
        control("spectatorIntelHelp").put(
            "textContent",
            if read!(current_lang) == v("en") {
                v("Separate overlay intel settings for spectated games.")
            } else {
                v("Отдельные настройки подсказок для чужих игр.")
            },
        );
    }
    bindings::translate_block(read!(current_lang), v("matchIntelEnabled"));
    if (control("spectatorGameLabelTemplate")).is_truthy() {
        control("spectatorGameLabelTemplate").put("placeholder", v("Spectating game: {game_id}"));
    }
    bindings::translate_block(read!(current_lang), v("showPlayerRanks"));
    if !((read!(latest_update_status)).is_truthy()) {
        control("updateStatus").put("textContent", t(v("updateOnlyReleases")));
    }
    bindings::translate_block(read!(current_lang), v("backupTitle"));
    if !((control("backupStatus").prop("dataset").prop("custom")).is_truthy()) {
        control("backupStatus").put("textContent", t(v("backupHelp")));
    }
    bindings::translate_block(read!(current_lang), v("assetsTitle"));
    apply_prediction_type_language(NONE);
    NONE
}

pub(super) fn set_text(target: Value, key: Value) -> Value {
    let el = if target.js_typeof() == v("string") {
        builtin("document").invoke("querySelector", std::slice::from_ref(&target))
    } else {
        target.clone()
    };
    if el.is_truthy() {
        el.put("textContent", t(key.clone()));
    }
    NONE
}

pub(super) fn set_page_tab_labels() -> Value {
    bindings::translate_tabs(read!(current_lang));
    NONE
}

pub(super) fn set_label_text(label: Value, text: Value) -> Value {
    bindings::label_text(label.clone(), text.clone());
    NONE
}

pub(super) fn set_option_text(select: Value, value: Value, text: Value) -> Value {
    bindings::option_text(select.clone(), value.clone(), text.clone());
    NONE
}

pub(super) fn apply_condition_options(select: Value) -> Value {
    bindings::options(select.clone(), read!(current_lang), v("own"), v(true));
    NONE
}

pub(super) fn apply_metric_options(select: Value, profile: Value) -> Value {
    let profile = profile.default_arg(|| v("own"));
    bindings::options(
        select.clone(),
        read!(current_lang),
        profile.clone(),
        v(false),
    );
    NONE
}
