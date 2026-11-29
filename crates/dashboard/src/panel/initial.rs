//! Initial in the local dashboard.
use super::*;
pub(super) fn bind_initialize() {
    bindings::setup_prediction_panels();
    write!(els, bindings::controls());
    write!(snapshot, NULL);
    write!(last_template_input, NULL);
    write!(prediction_config_save_timer, NULL);
    write!(
        prediction_config_save_timers,
        record([("own", NULL), ("spectator", NULL)])
    );
    write!(overlay_position_save_timer, NULL);
    write!(streamer_goal_style_save_timer, NULL);
    write!(pending_streamer_goal_match_intel, NULL);
    write!(streamer_goal_save_revision, v(0));
    write!(
        active_page,
        builtin("localStorage")
            .invoke("getItem", &[v("dsk.activePage")])
            .or_value(|| v("protection"))
    );
    write!(editing_notable_player_account_id, v(""));
    write!(editing_streamer_account_id, v(""));
    write!(streamer_settings_account_lock_ms, (v(5) * v(60)) * v(1000));
    write!(
        active_streamer_settings_account_id,
        builtin("localStorage")
            .invoke("getItem", &[v("dsk.streamerSettingsAccount")])
            .or_value(|| v(""))
    );
    write!(
        active_streamer_settings_account_touched_at,
        v(builtin("localStorage")
            .invoke("getItem", &[v("dsk.streamerSettingsAccountTouchedAt")])
            .or_value(|| v(0))
            .unchecked_into_f64())
    );
    write!(
        active_overlay_position_key,
        builtin("localStorage")
            .invoke("getItem", &[v("dsk.overlayPositionTarget")])
            .or_value(|| v("streamerStatsGame"))
    );
    write!(latest_update_status, NULL);
    write!(
        preview_rank_medal_thresholds,
        list(&[
            record([
                ("medal", v(0)),
                ("name", v("Unranked")),
                ("minMmr", v(0)),
                ("starStep", v(0))
            ]),
            record([
                ("medal", v(1)),
                ("name", v("Herald")),
                ("minMmr", v(0)),
                ("starStep", v(154))
            ]),
            record([
                ("medal", v(2)),
                ("name", v("Guardian")),
                ("minMmr", v(770)),
                ("starStep", v(154))
            ]),
            record([
                ("medal", v(3)),
                ("name", v("Crusader")),
                ("minMmr", v(1540)),
                ("starStep", v(154))
            ]),
            record([
                ("medal", v(4)),
                ("name", v("Archon")),
                ("minMmr", v(2310)),
                ("starStep", v(154))
            ]),
            record([
                ("medal", v(5)),
                ("name", v("Legend")),
                ("minMmr", v(3080)),
                ("starStep", v(154))
            ]),
            record([
                ("medal", v(6)),
                ("name", v("Ancient")),
                ("minMmr", v(3850)),
                ("starStep", v(154))
            ]),
            record([
                ("medal", v(7)),
                ("name", v("Divine")),
                ("minMmr", v(4620)),
                ("starStep", v(200))
            ]),
            record([
                ("medal", v(8)),
                ("name", v("Immortal")),
                ("minMmr", v(5620)),
                ("starStep", v(0))
            ])
        ])
    );
    write!(
        overlay_position_keys,
        bindings::resource(v("overlayPositionKeys"))
    );
    if read!(active_overlay_position_key) == v("streamerMmrGoal") {
        write!(active_overlay_position_key, v("streamerMmrGoalGame"));
    }
    if !((read!(overlay_position_keys).invoke("includes", &[read!(active_overlay_position_key)]))
        .is_truthy())
    {
        write!(active_overlay_position_key, v("streamerStatsGame"));
    }
    write!(
        streamer_mmr_goal_templates,
        bindings::resource(v("streamerMmrGoalTemplates"))
    );
    write!(
        streamer_mmr_goal_style_defaults,
        bindings::resource(v("streamerMmrGoalStyleDefaults"))
    );
    write!(
        streamer_goal_css_snippets,
        bindings::resource(v("streamerGoalCssSnippets"))
    );
    write!(
        overlay_preview_boxes,
        bindings::resource(v("overlayPreviewBoxes"))
    );
    if !((read!(overlay_position_keys).invoke("includes", &[read!(active_overlay_position_key)]))
        .is_truthy())
    {
        write!(active_overlay_position_key, v("streamerStatsGame"));
    }
    if (control("overlayPreviewBackground")).is_truthy() {
        let saved_preview_background =
            builtin("localStorage").invoke("getItem", &[v("dsk.overlayPreviewBackground")]);
        if (list(&[v("screenshot"), v("black"), v("white")])
            .invoke("includes", std::slice::from_ref(&saved_preview_background)))
        .is_truthy()
        {
            control("overlayPreviewBackground").put("value", saved_preview_background.clone());
        }
    }
    if (control("overlayPositionTarget")).is_truthy() {
        control("overlayPositionTarget").put("value", read!(active_overlay_position_key));
    }
    builtin("document")
        .invoke("querySelectorAll", &[v("[data-collapsible-section]")])
        .each(|section, _| {
            let key = section.prop("dataset").prop("collapsibleSection");
            let saved = builtin("localStorage").invoke(
                "getItem",
                &[v(format!("dsk.section.{}", web::text(key.clone())))],
            );
            if saved == v("open") {
                section.put("open", v(true));
            }
            if saved == v("closed") {
                section.put("open", v(false));
            }
            section.invoke(
                "addEventListener",
                &[v("toggle"), {
                    let key = key.clone();
                    let section = section.clone();
                    callback0(move || {
                        builtin("localStorage").invoke(
                            "setItem",
                            &[
                                v(format!("dsk.section.{}", web::text(key.clone()))),
                                (if (section.prop("open")).is_truthy() {
                                    v("open")
                                } else {
                                    v("closed")
                                }),
                            ],
                        );
                        NONE
                    })
                }],
            );
            NONE
        });
    write!(current_lang, resolve_language(v("auto")));
    write!(current_language_setting, v("auto"));
    write!(
        builtin_prediction_type_defs,
        bindings::resource(v("builtinPredictionTypeDefs"))
    );
    write!(
        spectator_builtin_prediction_type_defs,
        bindings::resource(v("spectatorBuiltinPredictionTypeDefs"))
    );
    write!(
        prediction_editor_states,
        record([
            (
                "own",
                record([
                    ("defs", {
                        let mut entries = Vec::new();
                        entries.extend(web::items(&read!(builtin_prediction_type_defs)));
                        list(&entries)
                    }),
                    ("controlKey", v(""))
                ])
            ),
            (
                "spectator",
                record([
                    ("defs", {
                        let mut entries = Vec::new();
                        entries.extend(web::items(&read!(spectator_builtin_prediction_type_defs)));
                        list(&entries)
                    }),
                    ("controlKey", v(""))
                ])
            )
        ])
    );
    build_prediction_type_controls(v("own"));
    build_prediction_type_controls(v("spectator"));
    set_active_page(read!(active_page));
    bindings::backup_checks(v(true));
    write!(
        stream,
        bindings::subscribe({
            callback1(move |data| {
                write!(snapshot, data.clone());
                render(read!(snapshot));
                bindings::refresh_assets(v(false));
                NONE
            })
        })
    );
}
