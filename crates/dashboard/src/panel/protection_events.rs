//! Protection events in the local dashboard.
use super::*;
pub(super) fn save_protection(patch: Value) -> Value {
    promise(async move {
        wait(api(v("/api/protection"), patch.clone(), NONE)).await?;
        Ok(NONE)
    })
}

fn on_change(id: &str, callback: impl FnMut() -> Value + 'static) {
    control(id).invoke("addEventListener", &[v("change"), callback0(callback)]);
}
pub(super) fn bind_protection_events() {
    for (name, field) in [
        ("autoDraft", "checked"),
        ("autoMinimap", "checked"),
        ("autoQueue", "checked"),
        ("queueAutoMode", "value"),
        ("draftHideMode", "value"),
        ("minimapSize", "value"),
        ("minimapSide", "value"),
        ("minimapStyle", "value"),
        ("queueMode", "value"),
    ] {
        on_change(name, move || {
            save_protection(record([(name, control(name).prop(field))])).alert_on_error()
        });
    }
    for (name, affects_visibility) in [
        ("matchIntelEnabled", true),
        ("showPlayerRanks", true),
        ("showPlayerFlags", true),
        ("showAegisTimer", false),
        ("showRoshanTimer", false),
        ("rankDisplayMode", true),
        ("rankDisplayMinutes", false),
    ] {
        on_change(name, move || {
            if affects_visibility {
                update_match_intel_field_visibility();
            }
            save_protection(record([("matchIntel", protection_match_intel_from_form())]))
                .alert_on_error()
        });
    }
    list(&[
        control("spectatorMatchIntelEnabled"),
        control("spectatorGameLabelEnabled"),
        control("spectatorShowPlayerRanks"),
        control("spectatorShowPlayerFlags"),
        control("spectatorShowAegisTimer"),
        control("spectatorShowRoshanTimer"),
        control("spectatorRankDisplayMode"),
    ])
    .invoke("filter", &[builtin("Boolean")])
    .each(|input, _| {
        input.invoke(
            "addEventListener",
            &[v("change"), {
                callback0(move || {
                    update_spectator_match_intel_field_visibility();
                    save_protection(record([(
                        "spectatorMatchIntel",
                        spectator_match_intel_config_from_form(),
                    )]))
                    .alert_on_error();
                    NONE
                })
            }],
        )
    });
    control("spectatorRankDisplayMinutes").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                save_protection(record([(
                    "spectatorMatchIntel",
                    spectator_match_intel_config_from_form(),
                )]))
                .alert_on_error()
            })
        }],
    );
    control("spectatorGameLabelTemplate").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                save_protection(record([(
                    "spectatorMatchIntel",
                    spectator_match_intel_config_from_form(),
                )]))
                .alert_on_error()
            })
        }],
    );
    list(&[
        control("showStreamerStats"),
        control("showStreamerRankMedal"),
        control("showStreamerMmr"),
        control("showStreamerWinLoss"),
        control("streamerWinLossMenuPosition"),
        control("streamerWinLossGamePosition"),
        control("hideStreamerStatsDuringDraft"),
        control("streamerMedalSource"),
        control("autoUpdateStreamerMmr"),
        control("menuMmrOcrEnabled"),
    ])
    .each(|input, _| {
        input.invoke(
            "addEventListener",
            &[v("change"), {
                let input = input.clone();
                callback0(move || {
                    if input == control("streamerMedalSource") {
                        mark_streamer_settings_account_interaction(NONE);
                    }
                    update_match_intel_field_visibility();
                    render_streamer_goal_preview(
                        read!(snapshot)
                            .prop("state")
                            .prop("streamerStats")
                            .or_value(object),
                        protection_match_intel_from_form(),
                        read!(active_streamer_settings_account_id),
                    );
                    save_protection(record([("matchIntel", protection_match_intel_from_form())]))
                        .alert_on_error();
                    NONE
                })
            }],
        )
    });
    control("pickMenuMmrOcrRegion").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                pick_menu_mmr_ocr_region().alert_on_error();
                NONE
            })
        }],
    );
    control("saveMenuMmrOcrRegion").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                save_menu_mmr_ocr_region().alert_on_error();
                NONE
            })
        }],
    );
    control("clearMenuMmrOcrRegion").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                clear_menu_mmr_ocr_region().alert_on_error();
                NONE
            })
        }],
    );
    list(&[
        control("showStreamerMmrGoal"),
        control("showStreamerMmrGoalInMenu"),
        control("showStreamerMmrGoalDuringDraft"),
        control("showStreamerMmrGoalInGame"),
        control("showStreamerMmrGoalProgress"),
        control("showStreamerMmrGoalBackground"),
        control("showStreamerMmrGoalCurrent"),
        control("showStreamerMmrGoalStart"),
        control("showStreamerMmrGoalTarget"),
        control("showStreamerMmrGoalDelta"),
        control("showStreamerMmrGoalRecord"),
        control("showStreamerMmrGoalWinRate"),
        control("showStreamerMmrGoalEta"),
    ])
    .each(|input, _| {
        input.invoke(
            "addEventListener",
            &[v("change"), {
                callback0(move || {
                    update_match_intel_field_visibility();
                    render_streamer_goal_preview(
                        read!(snapshot)
                            .prop("state")
                            .prop("streamerStats")
                            .or_value(object),
                        protection_match_intel_from_form(),
                        read!(active_streamer_settings_account_id),
                    );
                    flush_streamer_goal_settings_save().alert_on_error();
                    NONE
                })
            }],
        )
    });
    list(&[
        control("streamerMmrGoalTemplate"),
        control("streamerMmrGoalFillStart"),
        control("streamerMmrGoalFillEnd"),
        control("streamerMmrGoalTrack"),
        control("streamerMmrGoalAccent"),
        control("streamerMmrGoalText"),
        control("streamerMmrGoalBarHeight"),
        control("streamerMmrGoalBarRadius"),
        control("streamerMmrGoalGlow"),
        control("streamerMmrGoalAnimationSpeed"),
        control("streamerMmrGoalPaddingTop"),
        control("streamerMmrGoalPaddingRight"),
        control("streamerMmrGoalPaddingBottom"),
        control("streamerMmrGoalPaddingLeft"),
        control("streamerMmrGoalAnimated"),
        control("streamerMmrGoalStartPrefix"),
        control("streamerMmrGoalStartSuffix"),
        control("streamerMmrGoalCurrentPrefix"),
        control("streamerMmrGoalCurrentSuffix"),
        control("streamerMmrGoalTargetPrefix"),
        control("streamerMmrGoalTargetSuffix"),
        control("streamerMmrGoalDeltaPrefix"),
        control("streamerMmrGoalDeltaSuffix"),
        control("streamerMmrGoalCustomCss"),
    ])
    .each(|input, _| {
        input.invoke(
            "addEventListener",
            &[v("input"), {
                callback0(move || {
                    update_streamer_goal_style_outputs();
                    render_streamer_goal_preview(
                        read!(snapshot)
                            .prop("state")
                            .prop("streamerStats")
                            .or_value(object),
                        protection_match_intel_from_form(),
                        read!(active_streamer_settings_account_id),
                    );
                    schedule_streamer_goal_style_save();
                    NONE
                })
            }],
        );
        input.invoke(
            "addEventListener",
            &[v("change"), {
                callback0(move || {
                    update_streamer_goal_style_outputs();
                    render_streamer_goal_preview(
                        read!(snapshot)
                            .prop("state")
                            .prop("streamerStats")
                            .or_value(object),
                        protection_match_intel_from_form(),
                        read!(active_streamer_settings_account_id),
                    );
                    flush_streamer_goal_settings_save().alert_on_error();
                    NONE
                })
            }],
        );
        NONE
    });
    control("streamerGoalCssInsertButtons").each(|button, _| {
        button.invoke(
            "addEventListener",
            &[v("click"), {
                let button = button.clone();
                callback0(move || {
                    let selector = button.prop("dataset").prop("goalCssInsert");
                    if !(selector.is_truthy()) {
                        return NONE;
                    }
                    insert_streamer_goal_css(v(format!(
                        "{} {{\n  \n}}",
                        web::text(selector.clone())
                    )));
                    NONE
                })
            }],
        );
        NONE
    });
    control("streamerGoalCssSnippetButtons").each(|button, _| {
        button.invoke(
            "addEventListener",
            &[v("click"), {
                let button = button.clone();
                callback0(move || {
                    let snippet = read!(streamer_goal_css_snippets)
                        .prop(button.prop("dataset").prop("goalCssSnippet"));
                    if snippet.is_truthy() {
                        insert_streamer_goal_css(snippet.clone());
                    }
                    NONE
                })
            }],
        );
        NONE
    });
    control("streamerSettingsAccount").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                mark_streamer_settings_account_interaction(
                    control("streamerSettingsAccount")
                        .prop("value")
                        .or_value(|| v("")),
                );
                let match_intel = read!(snapshot)
                    .prop("config")
                    .prop("protection")
                    .prop("matchIntel")
                    .or_value(object);
                let stats = read!(snapshot)
                    .prop("state")
                    .prop("streamerStats")
                    .or_value(object);
                set_input_value(
                    control("streamerMmr"),
                    streamer_mmr_for_settings_account(
                        match_intel.clone(),
                        read!(active_streamer_settings_account_id),
                    ),
                );
                set_input_value(
                    control("streamerGoalMmr"),
                    streamer_goal_mmr_for_settings_account(
                        match_intel.clone(),
                        read!(active_streamer_settings_account_id),
                    ),
                );
                set_input_value(
                    control("streamerGoalStartMmr"),
                    streamer_goal_start_mmr_for_settings_account(
                        match_intel.clone(),
                        read!(active_streamer_settings_account_id),
                    ),
                );
                render_streamer_stats_preview(
                    stats.clone(),
                    match_intel.clone(),
                    read!(active_streamer_settings_account_id),
                );
                render_streamer_goal_preview(
                    stats.clone(),
                    match_intel.clone(),
                    read!(active_streamer_settings_account_id),
                );
                render_streamer_accounts(
                    match_intel.prop("streamerAccounts").or_value(|| list(&[])),
                    stats.clone(),
                    read!(active_streamer_settings_account_id),
                );
                update_streamer_goal_reset_button(read!(active_streamer_settings_account_id));
                NONE
            })
        }],
    );
    control("streamerMmr").invoke(
        "addEventListener",
        &[v("input"), {
            callback0(move || {
                mark_streamer_settings_account_interaction(NONE);
                render_streamer_goal_preview(
                    read!(snapshot)
                        .prop("state")
                        .prop("streamerStats")
                        .or_value(object),
                    read!(snapshot)
                        .prop("config")
                        .prop("protection")
                        .prop("matchIntel")
                        .or_value(object),
                    read!(active_streamer_settings_account_id),
                );
                NONE
            })
        }],
    );
    control("streamerMmr").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                mark_streamer_settings_account_interaction(NONE);
                save_protection(record([("matchIntel", protection_match_intel_from_form())]))
                    .alert_on_error();
                NONE
            })
        }],
    );
    control("streamerGoalMmr").invoke(
        "addEventListener",
        &[v("input"), {
            callback0(move || {
                mark_streamer_settings_account_interaction(NONE);
                render_streamer_goal_preview(
                    read!(snapshot)
                        .prop("state")
                        .prop("streamerStats")
                        .or_value(object),
                    read!(snapshot)
                        .prop("config")
                        .prop("protection")
                        .prop("matchIntel")
                        .or_value(object),
                    read!(active_streamer_settings_account_id),
                );
                schedule_streamer_goal_settings_save(NONE);
                NONE
            })
        }],
    );
    control("streamerGoalMmr").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                mark_streamer_settings_account_interaction(NONE);
                flush_streamer_goal_settings_save().alert_on_error();
                NONE
            })
        }],
    );
    control("streamerGoalStartMmr").invoke(
        "addEventListener",
        &[v("input"), {
            callback0(move || {
                mark_streamer_settings_account_interaction(NONE);
                render_streamer_goal_preview(
                    read!(snapshot)
                        .prop("state")
                        .prop("streamerStats")
                        .or_value(object),
                    read!(snapshot)
                        .prop("config")
                        .prop("protection")
                        .prop("matchIntel")
                        .or_value(object),
                    read!(active_streamer_settings_account_id),
                );
                schedule_streamer_goal_settings_save(NONE);
                NONE
            })
        }],
    );
    control("streamerGoalStartMmr").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                mark_streamer_settings_account_interaction(NONE);
                flush_streamer_goal_settings_save().alert_on_error();
                NONE
            })
        }],
    );
    list(&[
        control("streamerMmrWinDelta"),
        control("streamerMmrLossDelta"),
    ])
    .each(|input, _| {
        input.invoke(
            "addEventListener",
            &[v("change"), {
                callback0(move || {
                    save_protection(record([("matchIntel", protection_match_intel_from_form())]))
                        .alert_on_error()
                })
            }],
        );
        NONE
    });
    list(&[
        control("streamerAccountId"),
        control("streamerAccountLabel"),
        control("streamerAccountMmr"),
    ])
    .each(|input, _| {
        input.invoke(
            "addEventListener",
            &[v("input"), {
                callback0(move || {
                    mark_streamer_settings_account_interaction(
                        read!(editing_streamer_account_id)
                            .or_value(|| read!(active_streamer_settings_account_id)),
                    );
                    NONE
                })
            }],
        )
    });
    control("pageTabs").each(|tab, _| {
        tab.invoke(
            "addEventListener",
            &[v("click"), {
                let tab = tab.clone();
                callback0(move || set_active_page(tab.prop("dataset").prop("pageTarget")))
            }],
        );
        NONE
    });
    control("addNotablePlayer").invoke(
        "addEventListener",
        &[v("click"), callback0(add_custom_notable_player)],
    );
    control("cancelNotablePlayerEdit").invoke(
        "addEventListener",
        &[v("click"), callback0(reset_notable_player_editor)],
    );
    control("addStreamerAccount").invoke(
        "addEventListener",
        &[v("click"), callback0(add_streamer_account)],
    );
    control("cancelStreamerAccountEdit").invoke(
        "addEventListener",
        &[v("click"), callback0(reset_streamer_account_editor)],
    );
    control("streamerAccountRows").invoke(
        "addEventListener",
        &[v("click"), {
            callback1(move |event| {
                let row = event
                    .prop("target")
                    .invoke("closest", &[v(".streamer-account-row")]);
                if !(row.is_truthy()) {
                    return NONE;
                }
                if (event
                    .prop("target")
                    .invoke("matches", &[v("[data-action=\"edit-streamer-account\"]")]))
                .is_truthy()
                {
                    edit_streamer_account(row.clone());
                    return NONE;
                }
                if (event
                    .prop("target")
                    .invoke("matches", &[v("[data-action=\"remove-streamer-account\"]")]))
                .is_truthy()
                {
                    if row.prop("dataset").prop("accountId") == read!(editing_streamer_account_id) {
                        reset_streamer_account_editor();
                    }
                    row.invoke("remove", &[]);
                    save_protection(record([("matchIntel", protection_match_intel_from_form())]))
                        .alert_on_error();
                }
                NONE
            })
        }],
    );
    control("customNotablePlayersRows").invoke(
        "addEventListener",
        &[v("click"), {
            callback1(move |event| {
                let row = event
                    .prop("target")
                    .invoke("closest", &[v(".notable-player-row")]);
                if !(row.is_truthy()) {
                    return NONE;
                }
                if (event
                    .prop("target")
                    .invoke("matches", &[v("[data-action=\"edit-notable-player\"]")]))
                .is_truthy()
                {
                    edit_custom_notable_player(row.clone());
                    return NONE;
                }
                if (event
                    .prop("target")
                    .invoke("matches", &[v("[data-action=\"remove-notable-player\"]")]))
                .is_truthy()
                {
                    if row.prop("dataset").prop("accountId")
                        == read!(editing_notable_player_account_id)
                    {
                        reset_notable_player_editor();
                    }
                    row.invoke("remove", &[]);
                    save_protection(record([("matchIntel", protection_match_intel_from_form())]))
                        .alert_on_error();
                }
                NONE
            })
        }],
    );
    control("manualDraft").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                save_protection(record([(
                    "manualDraft",
                    next_manual_protection_state(v("manualDraft"), v("draft")),
                )]))
                .alert_on_error()
            })
        }],
    );
    control("manualMinimap").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                save_protection(record([(
                    "manualMinimap",
                    next_manual_protection_state(v("manualMinimap"), v("minimap")),
                )]))
                .alert_on_error()
            })
        }],
    );
    control("manualTopBar").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                save_protection(record([(
                    "manualTopBar",
                    next_manual_protection_state(v("manualTopBar"), v("topBar")),
                )]))
                .alert_on_error()
            })
        }],
    );
    control("manualQueue").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                save_protection(record([(
                    "manualQueue",
                    next_manual_protection_state(v("manualQueue"), v("queue")),
                )]))
                .alert_on_error()
            })
        }],
    );
    control("resetStreamerStats").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || api(v("/api/streamer-stats/reset"), object(), NONE).alert_on_error())
        }],
    );
    control("resetStreamerGoalRecord").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || reset_streamer_goal_record_for_selected_account().alert_on_error())
        }],
    );
    control("restoreStreamerStats").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                api(v("/api/streamer-stats/restore"), object(), NONE).alert_on_error()
            })
        }],
    );
    control("overlayPreviewBackground").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                builtin("localStorage").invoke(
                    "setItem",
                    &[
                        v("dsk.overlayPreviewBackground"),
                        control("overlayPreviewBackground").prop("value"),
                    ],
                );
                render_overlay_position_previews();
                NONE
            })
        }],
    );
    control("overlayPositionTarget").invoke(
        "addEventListener",
        &[v("change"), {
            callback0(move || {
                write!(
                    active_overlay_position_key,
                    if (read!(overlay_position_keys).invoke(
                        "includes",
                        &[control("overlayPositionTarget").prop("value")]
                    ))
                    .is_truthy()
                    {
                        control("overlayPositionTarget").prop("value")
                    } else {
                        v("streamerStatsGame")
                    }
                );
                builtin("localStorage").invoke(
                    "setItem",
                    &[
                        v("dsk.overlayPositionTarget"),
                        read!(active_overlay_position_key),
                    ],
                );
                render_overlay_position_previews();
                NONE
            })
        }],
    );
    for key in web::items(&read!(overlay_position_keys)) {
        {
            for axis in web::items(&list(&[v("X"), v("Y")])) {
                {
                    let input = read!(els).prop(v(format!(
                        "{}{}",
                        web::text(key.clone()),
                        web::text(axis.clone())
                    )));
                    input.invoke(
                        "addEventListener",
                        &[v("input"), {
                            callback0(move || {
                                render_overlay_position_previews();
                                schedule_overlay_position_save();
                                NONE
                            })
                        }],
                    );
                    input.invoke(
                        "addEventListener",
                        &[v("change"), {
                            callback0(move || {
                                render_overlay_position_previews();
                                save_protection(record([(
                                    "matchIntel",
                                    protection_match_intel_from_form(),
                                )]))
                                .alert_on_error();
                                NONE
                            })
                        }],
                    );
                }
            }
        }
    }
    builtin("document")
        .invoke("querySelectorAll", &[v("[data-reset-position]")])
        .each(|button, _| {
            button.invoke(
                "addEventListener",
                &[v("click"), {
                    let button = button.clone();
                    callback0(move || {
                        let key = button.prop("dataset").prop("resetPosition");
                        if !((read!(overlay_position_keys)
                            .invoke("includes", std::slice::from_ref(&key)))
                        .is_truthy())
                        {
                            return NONE;
                        }
                        let box_ = read!(overlay_preview_boxes)
                            .prop(key.clone())
                            .or_value(|| record([("left", v(0)), ("top", v(0))]));
                        let base = overlay_visual_base(box_.clone());
                        read!(els)
                            .prop(v(format!("{}X", web::text(key.clone()))))
                            .put("value", v(web::text(base.prop("left"))));
                        read!(els)
                            .prop(v(format!("{}Y", web::text(key.clone()))))
                            .put("value", v(web::text(base.prop("top"))));
                        render_overlay_position_previews();
                        save_protection(record([(
                            "matchIntel",
                            protection_match_intel_from_form(),
                        )]))
                        .alert_on_error();
                        NONE
                    })
                }],
            );
            NONE
        });
    control("resetAllOverlayPositions").invoke(
        "addEventListener",
        &[v("click"), {
            callback0(move || {
                for key in web::items(&read!(overlay_position_keys)) {
                    {
                        let box_ = read!(overlay_preview_boxes)
                            .prop(key.clone())
                            .or_value(|| record([("left", v(0)), ("top", v(0))]));
                        let base = overlay_visual_base(box_.clone());
                        if (read!(els).prop(v(format!("{}X", web::text(key.clone()))))).is_truthy()
                        {
                            read!(els)
                                .prop(v(format!("{}X", web::text(key.clone()))))
                                .put("value", v(web::text(base.prop("left"))));
                        }
                        if (read!(els).prop(v(format!("{}Y", web::text(key.clone()))))).is_truthy()
                        {
                            read!(els)
                                .prop(v(format!("{}Y", web::text(key.clone()))))
                                .put("value", v(web::text(base.prop("top"))));
                        }
                    }
                }
                render_overlay_position_previews();
                save_protection(record([("matchIntel", protection_match_intel_from_form())]))
                    .alert_on_error();
                NONE
            })
        }],
    );
}
