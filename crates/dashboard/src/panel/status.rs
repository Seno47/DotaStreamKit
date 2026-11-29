//! Status in the local dashboard.
use super::*;
pub(super) fn render_app_version(version: Value, update: Value) -> Value {
    let update = update.default_arg(|| NULL);
    if !((control("appVersion")).is_truthy()) {
        return NONE;
    }
    let base = v(format!(
        "{}: {}",
        web::text(t(v("installedVersion"))),
        web::text(version.clone().or_value(|| v("-")))
    ));
    let update_available = update
        .prop("updateAvailable")
        .and_value(|| update.prop("latestVersion"));
    control("appVersion").invoke(
        "replaceChildren",
        &[builtin("document").invoke("createTextNode", std::slice::from_ref(&base))],
    );
    if update_available.is_truthy() {
        control("appVersion").invoke(
            "append",
            &[builtin("document").invoke("createTextNode", &[v(" / ")])],
        );
        let button = builtin("document").invoke("createElement", &[v("button")]);
        button.put("type", v("button"));
        button.put("className", v("app-version-update"));
        button.prop("dataset").put("installUpdateInline", v("true"));
        button.put(
            "textContent",
            t(v("updateAvailableInline"))
                .invoke("replace", &[v("{version}"), update.prop("latestVersion")]),
        );
        control("appVersion").invoke("append", std::slice::from_ref(&button));
    }
    control("appVersion").prop("classList").invoke(
        "toggle",
        &[v("has-update"), v(update_available.is_truthy())],
    );
    control("appVersion").put(
        "title",
        update.prop("error").or_value(|| {
            if (update.prop("checking")).is_truthy() {
                t(v("updateChecking"))
            } else {
                v("")
            }
        }),
    );
    NONE
}

pub(super) fn render_update_status_text(status: Value) -> Value {
    if !((control("updateStatus")).is_truthy()) {
        return NONE;
    }
    control("updateStatus")
        .prop("dataset")
        .put("custom", v("true"));
    control("updateStatus").invoke("replaceChildren", &[]);
    if (status.prop("updateAvailable")).is_truthy() {
        control("updateStatus").invoke(
            "append",
            &[builtin("document").invoke(
                "createTextNode",
                &[t(v("updateAvailable"))
                    .invoke("replace", &[v("{version}"), status.prop("latestVersion")])],
            )],
        );
        control("updateStatus").invoke(
            "append",
            &[builtin("document").invoke("createTextNode", &[v(" ")])],
        );
        let button = builtin("document").invoke("createElement", &[v("button")]);
        button.put("type", v("button"));
        button.put("className", v("inline-update-button"));
        button.prop("dataset").put("installUpdateInline", v("true"));
        button.put(
            "textContent",
            t(v(if uses_release_download() {
                "openRelease"
            } else {
                "installUpdateInline"
            })),
        );
        control("updateStatus").invoke("append", std::slice::from_ref(&button));
    } else {
        control("updateStatus").put(
            "textContent",
            t(v("updateCurrent")).invoke(
                "replace",
                &[
                    v("{version}"),
                    status.prop("currentVersion").or_value(|| v("-")),
                ],
            ),
        );
    }
    NONE
}

pub(super) fn render_server_update_status(update: Value) -> Value {
    if (!((update.prop("checkedAt")).is_truthy()) && !((update.prop("checking")).is_truthy()))
        && !((update.prop("error")).is_truthy())
    {
        return NONE;
    }
    write!(
        latest_update_status,
        record([
            ("currentVersion", update.prop("currentVersion")),
            ("latestVersion", update.prop("latestVersion")),
            (
                "updateAvailable",
                v(update.prop("updateAvailable") == v(true))
            ),
            ("releaseUrl", update.prop("releaseUrl").or_value(|| v("")))
        ])
    );
    control("installUpdate").put(
        "disabled",
        v(!((read!(latest_update_status).prop("updateAvailable")).is_truthy())),
    );
    if (update.prop("checking")).is_truthy() {
        control("updateStatus")
            .prop("dataset")
            .put("custom", v("true"));
        control("updateStatus").put("textContent", t(v("updateChecking")));
    } else if (update.prop("error")).is_truthy() {
        control("updateStatus")
            .prop("dataset")
            .put("custom", v("true"));
        control("updateStatus").put("textContent", update.prop("error"));
    } else {
        render_update_status_text(update.clone());
    }
    NONE
}

pub(super) fn render(data: Value) -> Value {
    let config = data.clone().prop("config");
    let state = data.clone().prop("state");
    apply_language(config.clone());
    broadcast::render(&config.prop("broadcast"), &state);
    render_app_version(data.prop("version"), state.prop("update"));
    control("gsiStatus").put(
        "textContent",
        if (state.prop("gsi").prop("connected")).is_truthy() {
            v("Dota GSI online")
        } else {
            v("Dota GSI offline")
        },
    );
    control("gsiStatus").put(
        "className",
        v(format!(
            "pill {}",
            web::text(if (state.prop("gsi").prop("connected")).is_truthy() {
                v("ok")
            } else {
                v("bad")
            })
        )),
    );
    let live_suffix = if state.prop("twitch").prop("isLive") == v(true) {
        v(" / live")
    } else {
        if state.prop("twitch").prop("isLive") == v(false) {
            v(" / offline")
        } else {
            v("")
        }
    };
    let forced_stream_suffix = if (config.prop("predictions").prop("forceStreamOnline")).is_truthy()
        || (config
            .prop("spectatorPredictions")
            .prop("forceStreamOnline"))
        .is_truthy()
    {
        v(format!(" / {}", web::text(t(v("streamForcedShort")))))
    } else {
        v("")
    };
    let prediction_channel = state
        .prop("twitch")
        .prop("effectiveBroadcasterLogin")
        .or_value(|| state.prop("twitch").prop("broadcasterLogin"))
        .or_value(|| v("Twitch"));
    control("twitchStatus").put(
        "textContent",
        if (state.prop("twitch").prop("authenticated")).is_truthy() {
            if (state.prop("twitch").prop("needsReconnect")).is_truthy() {
                v(format!(
                    "Twitch: {} / reconnect",
                    web::text(state.prop("twitch").prop("broadcasterLogin"))
                ))
            } else {
                v(format!(
                    "Twitch: {}{}{}",
                    web::text(prediction_channel.clone()),
                    web::text(live_suffix.clone()),
                    web::text(forced_stream_suffix.clone())
                ))
            }
        } else {
            if (state.prop("twitch").prop("needsReconnect")).is_truthy() {
                t(v("twitchReconnect"))
            } else {
                t(v("twitchDisconnected"))
            }
        },
    );
    control("twitchStatus").put(
        "className",
        v(format!(
            "pill {}",
            web::text(
                if (state.prop("twitch").prop("authenticated")).is_truthy()
                    && !((state.prop("twitch").prop("needsReconnect")).is_truthy())
                {
                    v("ok")
                } else {
                    v("bad")
                }
            )
        )),
    );
    bindings::write_settings(
        v("protection"),
        builtin("JSON").invoke("stringify", &[config.prop("protection")]),
    );
    let match_intel = apply_pending_streamer_goal_match_intel(
        config
            .prop("protection")
            .prop("matchIntel")
            .or_value(object),
    );
    bindings::write_settings(
        v("intel"),
        builtin("JSON").invoke("stringify", std::slice::from_ref(&match_intel)),
    );
    let legacy_win_loss_position = normalize_streamer_win_loss_position(
        match_intel.prop("streamerWinLossPosition"),
        v("left"),
    );
    control("streamerWinLossMenuPosition").put(
        "value",
        normalize_streamer_win_loss_position(
            match_intel.prop("streamerWinLossMenuPosition"),
            legacy_win_loss_position.clone(),
        ),
    );
    control("streamerWinLossGamePosition").put(
        "value",
        normalize_streamer_win_loss_position(
            match_intel.prop("streamerWinLossGamePosition"),
            legacy_win_loss_position.clone(),
        ),
    );
    let goal_style = streamer_mmr_goal_style_from_settings(match_intel.clone());
    bindings::write_settings(
        v("style"),
        builtin("JSON").invoke("stringify", std::slice::from_ref(&goal_style)),
    );
    update_streamer_goal_style_outputs();
    let settings_account_id = sync_streamer_settings_account(
        match_intel.prop("streamerAccounts").or_value(|| list(&[])),
        state.prop("streamerStats").or_value(object),
    );
    set_input_value(
        control("streamerMmr"),
        streamer_mmr_for_settings_account(match_intel.clone(), settings_account_id.clone()),
    );
    set_input_value(
        control("streamerGoalMmr"),
        streamer_goal_mmr_for_settings_account(match_intel.clone(), settings_account_id.clone()),
    );
    set_input_value(
        control("streamerGoalStartMmr"),
        streamer_goal_start_mmr_for_settings_account(
            match_intel.clone(),
            settings_account_id.clone(),
        ),
    );
    update_menu_mmr_ocr_ui(
        match_intel.clone(),
        state.prop("menuMmrOcr").or_value(|| NULL),
        data.prop("menuMmrOcrSupport").or_value(|| NULL),
    );
    set_overlay_position_controls(match_intel.prop("overlayPositions").or_value(object));
    render_intel_summary(match_intel.clone());
    render_streamer_stats_status(
        state.prop("streamerStats").or_value(object),
        match_intel.clone(),
    );
    render_streamer_stats_preview(
        state.prop("streamerStats").or_value(object),
        match_intel.clone(),
        settings_account_id.clone(),
    );
    render_streamer_goal_preview(
        state.prop("streamerStats").or_value(object),
        match_intel.clone(),
        settings_account_id.clone(),
    );
    render_streamer_accounts(
        match_intel.prop("streamerAccounts").or_value(|| list(&[])),
        state.prop("streamerStats").or_value(object),
        settings_account_id.clone(),
    );
    update_streamer_goal_reset_button(settings_account_id.clone());
    render_custom_notable_players(match_intel.prop("customPlayers").or_value(|| list(&[])));
    update_match_intel_field_visibility();
    render_spectator_match_intel_config(
        config
            .prop("protection")
            .prop("spectatorMatchIntel")
            .or_value(|| match_intel.clone()),
    );
    toggle_button(
        control("manualDraft"),
        config.prop("protection").prop("manualDraft"),
        state.prop("protection").prop("draft"),
    );
    toggle_button(
        control("manualMinimap"),
        config.prop("protection").prop("manualMinimap"),
        state.prop("protection").prop("minimap"),
    );
    toggle_button(
        control("manualTopBar"),
        config.prop("protection").prop("manualTopBar"),
        state.prop("protection").prop("topBar"),
    );
    toggle_button(
        control("manualQueue"),
        config.prop("protection").prop("manualQueue"),
        state.prop("protection").prop("queue"),
    );
    control("gameState").put(
        "textContent",
        state.prop("gsi").prop("gameState").or_value(|| v("-")),
    );
    control("gameScreen").put(
        "textContent",
        if (state.prop("gsi").prop("leftGameView")).is_truthy() {
            t(v("gameScreenMenu"))
        } else {
            if (state.prop("gsi").prop("inGameScreen")).is_truthy() {
                t(v("gameScreenGame"))
            } else {
                v("-")
            }
        },
    );
    control("heroState").put(
        "textContent",
        if (state.prop("gsi").prop("playerHeroPicked")).is_truthy() {
            v(format!(
                "{}{}",
                web::text(
                    state
                        .prop("gsi")
                        .prop("heroName")
                        .or_value(|| state.prop("gsi").prop("heroId"))
                        .or_value(|| t(v("picked")))
                ),
                web::text(
                    if (state.prop("gsi").prop("ownPickPhaseEnded")).is_truthy() {
                        v(format!(" / {}", web::text(t(v("topbarOnly")))))
                    } else {
                        v("")
                    }
                )
            ))
        } else {
            v("-")
        },
    );
    control("clockTime").put(
        "textContent",
        state.prop("gsi").prop("clockTime").coalesce(|| v("-")),
    );
    control("matchId").put(
        "textContent",
        state.prop("gsi").prop("matchId").or_value(|| v("-")),
    );
    if (control("overlaySourceUrl")).is_truthy() {
        let configured_base = if (data.prop("serverNetworkingEnabled")).is_truthy()
            && (config.prop("deployment").prop("mode") == v("server"))
        {
            v(web::text(
                config
                    .prop("deployment")
                    .prop("publicBaseUrl")
                    .or_value(|| v("")),
            ))
            .invoke("replace", &[v(js_sys::RegExp::new("\\/+$", "")), v("")])
        } else {
            v("")
        };
        control("overlaySourceUrl").put(
            "textContent",
            v(format!(
                "{}/overlay.html",
                web::text(
                    configured_base
                        .clone()
                        .or_value(|| builtin("window").prop("location").prop("origin"))
                )
            )),
        );
    }
    control("deploymentMode").put(
        "value",
        config
            .prop("deployment")
            .prop("mode")
            .or_value(|| v("local")),
    );
    control("publicBaseUrl").put(
        "value",
        config
            .prop("deployment")
            .prop("publicBaseUrl")
            .or_value(|| v("")),
    );
    control("clientId").put(
        "value",
        config.prop("twitch").prop("clientId").or_value(|| v("")),
    );
    control("twitchChannelMode").put(
        "value",
        config
            .prop("twitch")
            .prop("channelMode")
            .or_value(|| v("personal")),
    );
    if builtin("document").prop("activeElement") != control("targetChannelLogin") {
        control("targetChannelLogin").put(
            "value",
            config
                .prop("twitch")
                .prop("targetChannelLogin")
                .or_value(|| config.prop("twitch").prop("targetBroadcasterLogin"))
                .or_value(|| v("")),
        );
    }
    control("effectiveRedirectUri").put(
        "textContent",
        state
            .prop("twitch")
            .prop("effectiveRedirectUri")
            .or_value(|| config.prop("twitch").prop("redirectUri"))
            .or_value(|| v("")),
    );
    let channel_live = if state.prop("twitch").prop("isLive") == v(true) {
        v(" / live")
    } else {
        if state.prop("twitch").prop("isLive") == v(false) {
            v(" / offline")
        } else {
            v(format!(" / {}", web::text(t(v("channelStatusUnknown")))))
        }
    };
    let checked_at = if (state.prop("twitch").prop("streamCheckedAt")).is_truthy() {
        v(format!(
            " / {} {}",
            web::text(t(v("checkedAt"))),
            web::text(
                construct("Date", &[state.prop("twitch").prop("streamCheckedAt")])
                    .invoke("toLocaleTimeString", &[])
            )
        ))
    } else {
        v("")
    };
    control("targetChannelStatus").put(
        "textContent",
        if (state.prop("twitch").prop("effectiveBroadcasterId")).is_truthy() {
            v(format!(
                "{}: {} ({}){}{}{}",
                web::text(t(v("channelMode"))),
                web::text(
                    state
                        .prop("twitch")
                        .prop("effectiveBroadcasterLogin")
                        .or_value(|| v("-"))
                ),
                web::text(state.prop("twitch").prop("effectiveBroadcasterId")),
                web::text(channel_live.clone()),
                web::text(checked_at.clone()),
                web::text(
                    if state.prop("twitch").prop("targetMatchesToken") == v(false) {
                        v(format!(" / {}", web::text(t(v("separateOauth")))))
                    } else {
                        v("")
                    }
                )
            ))
        } else {
            t(v("channelNotSelected"))
        },
    );
    update_conditional_visibility(config.clone());
    if builtin("document").prop("activeElement") != control("dotaPath") {
        control("dotaPath").put(
            "value",
            config.prop("dota").prop("installPath").or_value(|| v("")),
        );
    }
    render_prediction_editor_config(v("own"), config.prop("predictions"));
    render_prediction_editor_config(
        v("spectator"),
        config
            .prop("spectatorPredictions")
            .or_value(|| config.prop("predictions")),
    );
    control("autoInstallUpdates").put(
        "checked",
        v(config.prop("updates").prop("autoInstall") == v(true)),
    );
    control("autoInstallUpdates").put("disabled", v(uses_release_download()));
    if uses_release_download() {
        control("installUpdate").put("textContent", t(v("openRelease")));
    }
    render_server_update_status(state.prop("update"));
    render_prediction(
        state.prop("activePrediction"),
        state.prop("activePredictionMeta").prop("publication"),
    );
    render_events(state.prop("events").or_value(|| list(&[])));
    if !((read!(latest_update_status)).is_truthy())
        && !((builtin("sessionStorage").invoke("getItem", &[v("dsk.updateChecked")])).is_truthy())
    {
        builtin("sessionStorage").invoke("setItem", &[v("dsk.updateChecked"), v("1")]);
        check_updates(v(false)).invoke(
            "catch",
            &[{
                callback1(move |error| {
                    control("updateStatus")
                        .prop("dataset")
                        .put("custom", v("true"));
                    control("updateStatus").put("textContent", error.prop("message"));
                    NONE
                })
            }],
        );
    }
    NONE
}

pub(super) fn update_conditional_visibility(config: Value) -> Value {
    let server_mode = v(config
        .prop("deployment")
        .prop("mode")
        .or_value(|| v("local"))
        == v("server"));
    let separate_channel = v(config
        .prop("twitch")
        .prop("channelMode")
        .or_value(|| v("personal"))
        == v("separate"));
    builtin("document")
        .invoke("querySelectorAll", &[v("[data-visible-for=\"server\"]")])
        .each(|item, _| {
            item.put("hidden", v(!(server_mode.is_truthy())));
            NONE
        });
    builtin("document")
        .invoke(
            "querySelectorAll",
            &[v("[data-visible-for=\"separate-channel\"]")],
        )
        .each(|item, _| {
            item.put("hidden", v(!(separate_channel.is_truthy())));
            NONE
        });
    NONE
}

pub(super) fn toggle_button(
    button: Value,
    manual_enabled: Value,
    effective_enabled: Value,
) -> Value {
    button
        .prop("classList")
        .invoke("toggle", &[v("active"), v(manual_enabled.is_truthy())]);
    button.prop("classList").invoke(
        "toggle",
        &[
            v("auto-active"),
            v(effective_enabled.is_truthy()).and_value(|| v(!(manual_enabled.is_truthy()))),
        ],
    );
    button.invoke(
        "setAttribute",
        &[
            v("aria-pressed"),
            (if manual_enabled.is_truthy() {
                v("true")
            } else {
                v("false")
            }),
        ],
    );
    NONE
}

pub(super) fn set_input_value(input: Value, value: Value) -> Value {
    if builtin("document").prop("activeElement") != input {
        input.put("value", value.clone().coalesce(|| v("")));
    }
    NONE
}

pub(super) fn render_prediction_editor_config(profile: Value, config: Value) -> Value {
    let ctx = prediction_editor(profile.clone());
    if !((ctx.prop("form")).is_truthy()) || !(config.is_truthy()) {
        return NONE;
    }
    set_input_value(ctx.prop("predictionWindow"), config.prop("windowSeconds"));
    let auto_lock_at_game_seconds = v(config
        .prop("autoLockAtGameSeconds")
        .coalesce(|| v(60))
        .unchecked_into_f64());
    let auto_lock_at_game_start = builtin("Number")
        .invoke("isFinite", std::slice::from_ref(&auto_lock_at_game_seconds))
        .and_value(|| v((auto_lock_at_game_seconds).gt(&v(0))));
    ctx.prop("autoLockAtGameStart")
        .put("checked", auto_lock_at_game_start.clone());
    set_input_value(
        ctx.prop("autoLockAtGameSeconds"),
        if auto_lock_at_game_start.is_truthy() {
            auto_lock_at_game_seconds.clone()
        } else {
            v(60)
        },
    );
    update_prediction_auto_lock_visibility(ctx.clone());
    ctx.prop("autoCreate")
        .put("checked", config.prop("autoCreate"));
    ctx.prop("forceStreamOnline")
        .put("checked", v(config.prop("forceStreamOnline") == v(true)));
    ctx.prop("forceStreamOnlineHint").put(
        "hidden",
        v(!((ctx.prop("forceStreamOnline").prop("checked")).is_truthy())),
    );
    ctx.prop("autoResolve")
        .put("checked", config.prop("autoResolve"));
    ctx.prop("cancelUncontestedPrediction").put(
        "checked",
        v(config.prop("cancelUncontestedPrediction") == v(true)),
    );
    ctx.prop("cancelUncontestedHint").put(
        "hidden",
        v(!((ctx.prop("cancelUncontestedPrediction").prop("checked")).is_truthy())),
    );
    ctx.prop("autoCancelInvalidGame").put(
        "checked",
        config.prop("autoCancelInvalidGame").coalesce(|| v(true)),
    );
    ctx.prop("selectionMode").put(
        "value",
        config.prop("selectionMode").or_value(|| v("selected")),
    );
    sync_prediction_type_definitions(config.clone(), profile.clone());
    ctx.prop("selectedType").put(
        "value",
        config.prop("selectedType").or_value(|| v("win_loss")),
    );
    render_prediction_types(config.prop("types").or_value(object), profile.clone());
    render_prediction_type_visibility(profile.clone());
    render_prediction_type_previews(profile.clone());
    NONE
}

pub(super) fn render_spectator_match_intel_config(config: Value) -> Value {
    if !((control("spectatorMatchIntelEnabled")).is_truthy()) || !(config.is_truthy()) {
        return NONE;
    }
    bindings::write_settings(
        v("spectator"),
        builtin("JSON").invoke("stringify", std::slice::from_ref(&config)),
    );
    update_spectator_match_intel_field_visibility();
    NONE
}

pub(super) fn spectator_match_intel_config_from_form() -> Value {
    object()
        .extend_props(builtin("JSON").invoke("parse", &[bindings::read_settings(v("spectator"))]))
}

pub(super) fn update_spectator_match_intel_field_visibility() -> Value {
    if !((control("spectatorRankDisplayMinutesWrap")).is_truthy()) {
        return NONE;
    }
    control("spectatorRankDisplayMinutesWrap").put(
        "hidden",
        v(control("spectatorRankDisplayMode").prop("value") != v("minutes")),
    );
    if (control("spectatorGameLabelTemplateWrap")).is_truthy() {
        control("spectatorGameLabelTemplateWrap").put(
            "hidden",
            v(control("spectatorGameLabelEnabled").prop("checked") == v(false)),
        );
    }
    NONE
}

pub(super) fn render_streamer_stats_status(stats: Value, settings: Value) -> Value {
    let mmr = v(stats
        .prop("currentMmr")
        .or_value(|| settings.prop("streamerMmr"))
        .or_value(|| v(0))
        .unchecked_into_f64());
    let stream = if stats.prop("effectiveStreamOnline") == v(true) {
        t(v("streamerStatsOnline"))
    } else {
        if stats.prop("effectiveStreamOnline") == v(false) {
            t(v("streamerStatsOffline"))
        } else {
            t(v("streamerStatsUnknown"))
        }
    };
    let mut text = t(v("streamerStatsStatus"))
        .invoke(
            "replace",
            &[
                v("{wins}"),
                v(web::text(stats.prop("wins").or_value(|| v(0)))),
            ],
        )
        .invoke(
            "replace",
            &[
                v("{losses}"),
                v(web::text(stats.prop("losses").or_value(|| v(0)))),
            ],
        )
        .invoke(
            "replace",
            &[
                v("{mmr}"),
                (if (mmr).gt(&v(0)) {
                    v(web::text(
                        builtin("Math").invoke("trunc", std::slice::from_ref(&mmr)),
                    ))
                } else {
                    t(v("streamerStatsNoMmr"))
                }),
            ],
        )
        .invoke(
            "replace",
            &[
                v("{medal}"),
                stats
                    .prop("medal")
                    .prop("name")
                    .or_value(|| t(v("streamerStatsNoMedal"))),
            ],
        )
        .invoke("replace", &[v("{stream}"), stream.clone()]);
    if (stats.prop("previousSession")).is_truthy() {
        text = text.clone()
            + t(v("streamerStatsPrevious"))
                .invoke(
                    "replace",
                    &[
                        v("{wins}"),
                        v(web::text(
                            stats.prop("previousSession").prop("wins").or_value(|| v(0)),
                        )),
                    ],
                )
                .invoke(
                    "replace",
                    &[
                        v("{losses}"),
                        v(web::text(
                            stats
                                .prop("previousSession")
                                .prop("losses")
                                .or_value(|| v(0)),
                        )),
                    ],
                );
    }
    control("streamerStatsStatus").put("textContent", text.clone());
    control("restoreStreamerStats").put(
        "disabled",
        v(!((stats.prop("previousSession")).is_truthy())),
    );
    NONE
}

pub(super) fn render_intel_summary(settings: Value) -> Value {
    let enabled = v(settings.prop("enabled") != v(false));
    let notable_enabled = enabled.clone().and_value(|| {
        v(settings.prop("showPlayerRanks") != v(false))
            .or_value(|| v(settings.prop("showPlayerFlags") == v(true)))
    });
    let timers_enabled = enabled.clone().and_value(|| {
        v(settings.prop("showAegisTimer") != v(false))
            .or_value(|| v(settings.prop("showRoshanTimer") != v(false)))
    });
    let positions = settings.prop("overlayPositions").or_value(object);
    let customized = read!(overlay_position_keys).invoke(
        "some",
        &[{
            let positions = positions.clone();
            callback1(move |key| {
                let offset = normalize_overlay_offset(positions.prop(key.clone()));
                v(offset.prop("x") != v(0)).or_value(|| v(offset.prop("y") != v(0)))
            })
        }],
    );
    set_status_text(
        control("intelMatchStatus"),
        v("intelMatchStatus"),
        if enabled.is_truthy() {
            v("intelStatusOn")
        } else {
            v("intelStatusOff")
        },
    );
    set_status_text(
        control("intelNotableStatus"),
        v("intelNotableStatus"),
        if notable_enabled.is_truthy() {
            v("intelStatusOn")
        } else {
            v("intelStatusOff")
        },
    );
    set_status_text(
        control("intelRoshanStatus"),
        v("intelRoshanStatus"),
        if timers_enabled.is_truthy() {
            v("intelStatusOn")
        } else {
            v("intelStatusOff")
        },
    );
    set_status_text(
        control("intelPositionStatus"),
        v("intelPositionStatus"),
        if customized.is_truthy() {
            v("intelStatusCustom")
        } else {
            v("intelStatusDefault")
        },
    );
    NONE
}

pub(super) fn set_status_text(el: Value, template_key: Value, value_key: Value) -> Value {
    if !(el.is_truthy()) {
        return NONE;
    }
    el.put(
        "textContent",
        t(template_key.clone()).invoke("replace", &[v("{value}"), t(value_key.clone())]),
    );
    el.prop("dataset").put(
        "active",
        if (value_key == v("intelStatusOn")) || (value_key == v("intelStatusCustom")) {
            v("true")
        } else {
            v("false")
        },
    );
    NONE
}
