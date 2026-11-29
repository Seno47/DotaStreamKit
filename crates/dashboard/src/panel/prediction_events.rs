//! Prediction events in the local dashboard.
use super::*;
pub(super) fn bind_prediction_events() {
    builtin("document").invoke(
        "addEventListener",
        &[v("focusin"), {
            callback1(move |event| remember_template_input(event.prop("target")))
        }],
    );
    builtin("document").invoke("addEventListener", &[v("input"), {callback1(move |event| {if (event.prop("target").invoke("closest", &[v("#predictionForm, #predictionTypeForm, #predictionTypes, #spectatorPredictionForm, #spectatorPredictionTypeForm, #spectatorPredictionTypes")])).is_truthy() {let profile = prediction_profile_from_element(event.prop("target"));let card = event.prop("target").invoke("closest", &[v(".prediction-type")]);if card.is_truthy() {update_custom_condition_field_visibility(card.clone());}render_prediction_type_previews(profile.clone());}NONE})}]);
    builtin("document").invoke("addEventListener", &[v("change"), {callback1(move |event| {if (event.prop("target").invoke("closest", &[v("#predictionForm, #predictionTypeForm, #predictionTypes, #spectatorPredictionForm, #spectatorPredictionTypeForm, #spectatorPredictionTypes")])).is_truthy() {let profile = prediction_profile_from_element(event.prop("target"));let card = event.prop("target").invoke("closest", &[v(".prediction-type")]);if card.is_truthy() {update_custom_condition_field_visibility(card.clone());}render_prediction_type_previews(profile.clone());schedule_prediction_config_save(profile.clone());}NONE})}]);
    builtin("document").invoke(
        "addEventListener",
        &[v("click"), {
            callback1(move |event| {
                let delete_button = event
                    .prop("target")
                    .invoke("closest", &[v("[data-delete-template]")]);
                if !(delete_button.is_truthy()) {
                    return NONE;
                }
                let card = delete_button.invoke("closest", &[v(".prediction-type")]);
                if (card.prop("dataset").prop("type")).is_truthy() {
                    remove_custom_template(
                        card.prop("dataset").prop("type"),
                        prediction_profile_from_element(card.clone()),
                    );
                }
                NONE
            })
        }],
    );
    for profile in web::items(&prediction_profiles()) {
        {
            let ctx = prediction_editor(profile.clone());
            ctx.prop("selectedType").invoke(
                "addEventListener",
                &[v("change"), {
                    let profile = profile.clone();
                    callback0(move || {
                        render_prediction_type_visibility(profile.clone());
                        render_prediction_type_previews(profile.clone());
                        schedule_prediction_config_save(profile.clone());
                        NONE
                    })
                }],
            );
            ctx.prop("selectionMode").invoke(
                "addEventListener",
                &[v("change"), {
                    let profile = profile.clone();
                    callback0(move || {
                        render_prediction_type_visibility(profile.clone());
                        render_prediction_type_previews(profile.clone());
                        schedule_prediction_config_save(profile.clone());
                        NONE
                    })
                }],
            );
            ctx.prop("forceStreamOnline").invoke(
                "addEventListener",
                &[v("change"), {
                    let ctx = ctx.clone();
                    let profile = profile.clone();
                    callback0(move || {
                        ctx.prop("forceStreamOnlineHint").put(
                            "hidden",
                            v(!((ctx.prop("forceStreamOnline").prop("checked")).is_truthy())),
                        );
                        schedule_prediction_config_save(profile.clone());
                        NONE
                    })
                }],
            );
            ctx.prop("autoLockAtGameStart").invoke(
                "addEventListener",
                &[v("change"), {
                    let ctx = ctx.clone();
                    let profile = profile.clone();
                    callback0(move || {
                        update_prediction_auto_lock_visibility(ctx.clone());
                        schedule_prediction_config_save(profile.clone());
                        NONE
                    })
                }],
            );
            ctx.prop("cancelUncontestedPrediction").invoke(
                "addEventListener",
                &[v("change"), {
                    let ctx = ctx.clone();
                    let profile = profile.clone();
                    callback0(move || {
                        ctx.prop("cancelUncontestedHint").put(
                            "hidden",
                            v(!((ctx.prop("cancelUncontestedPrediction").prop("checked"))
                                .is_truthy())),
                        );
                        schedule_prediction_config_save(profile.clone());
                        NONE
                    })
                }],
            );
            ctx.prop("customCondition").invoke(
                "addEventListener",
                &[v("change"), {
                    let profile = profile.clone();
                    callback0(move || {
                        update_custom_builder_field_visibility_for_profile(profile.clone())
                    })
                }],
            );
        }
    }
    control("variableChips").each(|button, _| {
        button.invoke(
            "addEventListener",
            &[v("click"), {
                let button = button.clone();
                callback0(move || insert_variable(button.prop("dataset").prop("var")))
            }],
        );
        NONE
    });
}
