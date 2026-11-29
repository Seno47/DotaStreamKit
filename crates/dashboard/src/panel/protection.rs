//! Protection in the local dashboard.
use super::*;
pub(super) fn protection_match_intel_from_form() -> Value {
    let selected_account_id = v(web::text(
        read!(active_streamer_settings_account_id).or_value(|| v("")),
    ))
    .invoke("trim", &[]);
    let selected_account_is_bound = selected_account_id.clone().and_value(|| {
        v((control("streamerAccountRows").invoke(
            "querySelector",
            &[v(format!(
                ".streamer-account-row[data-account-id=\"{}\"]",
                web::text(
                    builtin("CSS").invoke("escape", std::slice::from_ref(&selected_account_id))
                )
            ))],
        ))
        .is_truthy())
    });
    let fallback_streamer_mmr = if selected_account_is_bound.is_truthy() {
        v(read!(snapshot)
            .prop("config")
            .prop("protection")
            .prop("matchIntel")
            .prop("streamerMmr")
            .or_value(|| v(0))
            .unchecked_into_f64())
    } else {
        v(control("streamerMmr").prop("value").unchecked_into_f64())
    };
    object()
        .extend_props(builtin("JSON").invoke("parse", &[bindings::read_settings(v("intel"))]))
        .with("streamerMmr", fallback_streamer_mmr.clone())
        .with(
            "streamerGoalMmr",
            if selected_account_is_bound.is_truthy() {
                v(read!(snapshot)
                    .prop("config")
                    .prop("protection")
                    .prop("matchIntel")
                    .prop("streamerGoalMmr")
                    .or_value(|| v(0))
                    .unchecked_into_f64())
            } else {
                v(control("streamerGoalMmr")
                    .prop("value")
                    .unchecked_into_f64())
            },
        )
        .with(
            "streamerGoalStartMmr",
            if selected_account_is_bound.is_truthy() {
                v(read!(snapshot)
                    .prop("config")
                    .prop("protection")
                    .prop("matchIntel")
                    .prop("streamerGoalStartMmr")
                    .or_value(|| v(0))
                    .unchecked_into_f64())
            } else {
                v(control("streamerGoalStartMmr")
                    .prop("value")
                    .unchecked_into_f64())
            },
        )
        .with("autoBindStreamerAccounts", v(true))
        .with("overlayPositions", overlay_positions_from_form())
        .with("streamerAccounts", streamer_accounts_from_form())
        .with("customPlayers", custom_notable_players_from_form())
}

pub(super) fn update_match_intel_field_visibility() -> Value {
    let match_intel_enabled = control("matchIntelEnabled").prop("checked");
    let notable_players_enabled = match_intel_enabled.clone().and_value(|| {
        control("showPlayerRanks")
            .prop("checked")
            .or_value(|| control("showPlayerFlags").prop("checked"))
    });
    let streamer_stats_enabled = control("showStreamerStats").prop("checked");
    let streamer_goal_enabled = streamer_stats_enabled
        .clone()
        .and_value(|| control("showStreamerMmrGoal").prop("checked"));
    control("showPlayerRanks")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(match_intel_enabled.is_truthy())));
    control("showPlayerFlags")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(match_intel_enabled.is_truthy())));
    control("showAegisTimer")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(match_intel_enabled.is_truthy())));
    control("showRoshanTimer")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(match_intel_enabled.is_truthy())));
    control("rankDisplayModeWrap").put("hidden", v(!(notable_players_enabled.is_truthy())));
    control("rankDisplayMinutesWrap").put(
        "hidden",
        v(!(notable_players_enabled.is_truthy())).or_value(|| {
            list(&[v("full_game"), v("pre_game_only")])
                .invoke("includes", &[control("rankDisplayMode").prop("value")])
        }),
    );
    control("streamerStatsWrap").put("hidden", v(false));
    control("showStreamerRankMedal")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_stats_enabled.is_truthy())));
    control("showStreamerMmr")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_stats_enabled.is_truthy())));
    control("showStreamerWinLoss")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_stats_enabled.is_truthy())));
    control("streamerWinLossMenuPositionWrap").put(
        "hidden",
        v(!(streamer_stats_enabled.is_truthy()))
            .or_value(|| v(!((control("showStreamerWinLoss").prop("checked")).is_truthy()))),
    );
    control("streamerWinLossGamePositionWrap").put(
        "hidden",
        v(!(streamer_stats_enabled.is_truthy()))
            .or_value(|| v(!((control("showStreamerWinLoss").prop("checked")).is_truthy()))),
    );
    control("hideStreamerStatsDuringDraft")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_stats_enabled.is_truthy())));
    control("showStreamerMmrGoal")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_stats_enabled.is_truthy())));
    control("showStreamerMmrGoalInMenu")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalDuringDraft")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalInGame")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalProgress")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalBackground")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalCurrent")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalStart")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalTarget")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalDelta")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalRecord")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalWinRate")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("showStreamerMmrGoalEta")
        .invoke("closest", &[v("label")])
        .put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    control("resetStreamerGoalRecord").put("hidden", v(!(streamer_goal_enabled.is_truthy())));
    update_streamer_goal_reset_button(read!(active_streamer_settings_account_id));
    list(&[
        control("streamerMmrGoalTemplateWrap"),
        control("streamerMmrGoalFillStartWrap"),
        control("streamerMmrGoalFillEndWrap"),
        control("streamerMmrGoalTrackWrap"),
        control("streamerMmrGoalAccentWrap"),
        control("streamerMmrGoalTextWrap"),
        control("streamerMmrGoalBarHeightWrap"),
        control("streamerMmrGoalBarRadiusWrap"),
        control("streamerMmrGoalGlowWrap"),
        control("streamerMmrGoalAnimationSpeedWrap"),
        control("streamerMmrGoalPaddingTopWrap"),
        control("streamerMmrGoalPaddingRightWrap"),
        control("streamerMmrGoalPaddingBottomWrap"),
        control("streamerMmrGoalPaddingLeftWrap"),
        control("streamerMmrGoalAnimated").invoke("closest", &[v("label")]),
        control("streamerMmrGoalStartPrefixWrap"),
        control("streamerMmrGoalStartSuffixWrap"),
        control("streamerMmrGoalCurrentPrefixWrap"),
        control("streamerMmrGoalCurrentSuffixWrap"),
        control("streamerMmrGoalTargetPrefixWrap"),
        control("streamerMmrGoalTargetSuffixWrap"),
        control("streamerMmrGoalDeltaPrefixWrap"),
        control("streamerMmrGoalDeltaSuffixWrap"),
        control("streamerMmrGoalCustomCssWrap"),
        control("streamerGoalCssTools"),
    ])
    .each(|element, _| {
        if element.is_truthy() {
            element.put("hidden", v(!(streamer_goal_enabled.is_truthy())));
        }
        NONE
    });
    control("streamerMedalSourceWrap").put(
        "hidden",
        v(!(streamer_stats_enabled.is_truthy()))
            .or_value(|| v(!((control("showStreamerRankMedal").prop("checked")).is_truthy()))),
    );
    control("streamerMmrWrap").put("hidden", v(false));
    control("streamerGoalWrap").put("hidden", v(false));
    control("autoUpdateStreamerMmr")
        .invoke("closest", &[v("label")])
        .put("hidden", v(false));
    control("streamerMmrWinDeltaWrap").put(
        "hidden",
        v(!((control("autoUpdateStreamerMmr").prop("checked")).is_truthy())),
    );
    control("streamerMmrLossDeltaWrap").put(
        "hidden",
        v(!((control("autoUpdateStreamerMmr").prop("checked")).is_truthy())),
    );
    control("streamerStatsStatus").put("hidden", v(!(streamer_stats_enabled.is_truthy())));
    control("resetStreamerStats").put("hidden", v(!(streamer_stats_enabled.is_truthy())));
    control("restoreStreamerStats").put("hidden", v(!(streamer_stats_enabled.is_truthy())));
    control("overlayPositionWrap").put("hidden", v(false));
    control("customNotablePlayersWrap").put("hidden", v(!(notable_players_enabled.is_truthy())));
    NONE
}

pub(super) fn next_manual_protection_state(config_key: Value, state_key: Value) -> Value {
    let manual_enabled = v((read!(snapshot)
        .prop("config")
        .prop("protection")
        .prop(config_key.clone()))
    .is_truthy());
    let effective_enabled = v((read!(snapshot)
        .prop("state")
        .prop("protection")
        .prop(state_key.clone()))
    .is_truthy());
    if manual_enabled.is_truthy() {
        return v(false);
    }
    if effective_enabled.is_truthy() {
        return v(false);
    }
    v(true)
}

pub(super) fn bind_protection() {
    control("clientId").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || save_twitch_app_config().alert_on_error())
        }],
    );
    control("clientSecret").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || save_twitch_app_config().alert_on_error())
        }],
    );
    control("deploymentMode").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || save_twitch_app_config().alert_on_error())
        }],
    );
    control("publicBaseUrl").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || save_twitch_app_config().alert_on_error())
        }],
    );
    control("twitchChannelMode").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || save_twitch_app_config().alert_on_error())
        }],
    );
    control("targetChannelLogin").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || save_twitch_app_config().alert_on_error())
        }],
    );
    control("clientSecret").invoke(
        "addEventListener",
        &[v("blur"), {
            callback0(move || {
                control("clientSecret").put("value", v(""));
                NONE
            })
        }],
    );
    control("dotaPath").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || save_dota_config().alert_on_error())
        }],
    );
    control("languageSelect").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                write!(
                    current_language_setting,
                    control("languageSelect").prop("value")
                );
                write!(
                    current_lang,
                    resolve_language(read!(current_language_setting))
                );
                apply_language(record([(
                    "ui",
                    record([("language", read!(current_language_setting))]),
                )]));
                prediction_profiles()
                    .each(|profile, _| render_prediction_type_previews(profile.clone()));
                save_ui_config().alert_on_error();
                NONE
            })
        }],
    );
}
