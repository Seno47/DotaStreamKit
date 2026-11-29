//! Stats in the local dashboard.
use super::*;
pub(super) fn render_streamer_stats_preview(
    stats: Value,
    settings: Value,
    selected_account_id: Value,
) -> Value {
    let selected_account_id = selected_account_id.default_arg(|| v(""));
    let account_id =
        v(web::text(selected_account_id.clone().or_value(|| v("")))).invoke("trim", &[]);
    let mmr = streamer_mmr_for_settings_account(settings.clone(), account_id.clone());
    let goal_mmr = streamer_goal_mmr_for_settings_account(settings.clone(), account_id.clone());
    let medal = streamer_preview_medal(
        stats.clone(),
        settings.clone(),
        account_id.clone(),
        mmr.clone(),
    );
    let medal_id = medal.prop("id").coalesce(|| v(0));
    let stars = v(medal.prop("stars").or_value(|| v(0)).unchecked_into_f64());
    let account_session = if account_id.is_truthy() {
        stats.prop("accountSessions").prop(account_id.clone())
    } else {
        NULL
    };
    control("streamerStatWins").put(
        "textContent",
        v(web::text(if account_id.is_truthy() {
            account_session.prop("wins").or_value(|| v(0))
        } else {
            stats.prop("wins").coalesce(|| v(0))
        })),
    );
    control("streamerStatLosses").put(
        "textContent",
        v(web::text(if account_id.is_truthy() {
            account_session.prop("losses").or_value(|| v(0))
        } else {
            stats.prop("losses").coalesce(|| v(0))
        })),
    );
    control("streamerCurrentAccount").put("textContent", account_id.clone().or_value(|| v("-")));
    control("streamerMedalName").put(
        "textContent",
        medal.prop("name").or_value(|| t(v("streamerMedalNoData"))),
    );
    let details = list(&[]);
    if medal.prop("source") == v("account") {
        details.invoke("push", &[t(v("streamerMedalByAccount"))]);
    }
    if medal.prop("source") == v("mmr") {
        details.invoke("push", &[t(v("streamerMedalByMmr"))]);
    }
    if (stars).gt(&v(0)) {
        details.invoke(
            "push",
            &[t(v("streamerMedalStars"))
                .invoke("replace", &[v("{stars}"), v(web::text(stars.clone()))])],
        );
    }
    if (mmr).gt(&v(0)) {
        details.invoke(
            "push",
            &[v(format!(
                "{} MMR",
                web::text(builtin("Math").invoke("trunc", std::slice::from_ref(&mmr)))
            ))],
        );
    }
    if (goal_mmr).gt(&v(0)) {
        details.invoke(
            "push",
            &[v(format!(
                "{} {}",
                web::text(t(v("streamerGoalMmr"))),
                web::text(builtin("Math").invoke("trunc", std::slice::from_ref(&goal_mmr)))
            ))],
        );
    }
    if account_id.is_truthy() {
        details.invoke(
            "push",
            &[v(format!("ID {}", web::text(account_id.clone())))],
        );
    }
    control("streamerMedalDetails").put(
        "textContent",
        details.invoke("join", &[v(" / ")]).or_value(|| v("-")),
    );
    let image_name = if medal_id == v("calibration") {
        v("rank-medal-calibration.png")
    } else {
        v(format!(
            "rank-medal-{}.png",
            web::text(v(medal_id.unchecked_into_f64()).or_value(|| v(0)))
        ))
    };
    control("streamerMedalImage").put(
        "src",
        v(format!("/assets/{}", web::text(image_name.clone()))),
    );
    control("streamerMedalPips").put(
        "hidden",
        v(
            !(((stars).gt(&v(0)) && (v(medal_id.unchecked_into_f64())).gt(&v(0)))
                && (v(medal_id.unchecked_into_f64())).lt(&v(8))),
        ),
    );
    if !((control("streamerMedalPips").prop("hidden")).is_truthy()) {
        control("streamerMedalPips").put(
            "src",
            v(format!(
                "/assets/rank-pip-{}.png",
                web::text(builtin("Math").invoke(
                    "min",
                    &[builtin("Math").invoke("max", &[stars.clone(), v(1)]), v(5)]
                ))
            )),
        );
    }
    control("streamerMedalCard")
        .prop("dataset")
        .put("source", medal.prop("source").or_value(|| v("none")));
    builtin("document")
        .invoke("querySelectorAll", &[v(".streamer-preview-medal")])
        .each(|preview, _| {
            let medal_image =
                preview.invoke("querySelector", &[v("img:not(.streamer-preview-pips)")]);
            let pips_image = preview.invoke("querySelector", &[v(".streamer-preview-pips")]);
            if medal_image.is_truthy() {
                medal_image.put(
                    "src",
                    v(format!("/assets/{}", web::text(image_name.clone()))),
                );
            }
            if pips_image.is_truthy() {
                pips_image.put("hidden", control("streamerMedalPips").prop("hidden"));
                if !((pips_image.prop("hidden")).is_truthy()) {
                    pips_image.put("src", control("streamerMedalPips").prop("src"));
                }
            }
            NONE
        });
    NONE
}

pub(super) fn render_streamer_goal_preview(
    stats: Value,
    settings: Value,
    selected_account_id: Value,
) -> Value {
    let selected_account_id = selected_account_id.default_arg(|| v(""));
    let goal = streamer_goal_preview_state(
        stats.clone(),
        settings.clone(),
        selected_account_id.clone(),
        NONE,
    );
    apply_streamer_goal_preview(
        control("streamerGoalPreview"),
        goal.clone(),
        settings.clone(),
    );
    let overlay_goal = streamer_overlay_goal_preview_state(stats.clone(), settings.clone());
    builtin("document")
        .invoke(
            "querySelectorAll",
            &[v(".overlay-position-item.streamer-goal-preview")],
        )
        .each(|preview, _| {
            apply_streamer_goal_preview(preview.clone(), overlay_goal.clone(), settings.clone());
            NONE
        });
    NONE
}

pub(super) fn streamer_goal_preview_state(
    stats: Value,
    settings: Value,
    selected_account_id: Value,
    options: Value,
) -> Value {
    let selected_account_id = selected_account_id.default_arg(|| v(""));
    let options = options.default_arg(object);
    let use_form_values = v(options.prop("useFormValues") != v(false));
    let account_id =
        v(web::text(selected_account_id.clone().or_value(|| v("")))).invoke("trim", &[]);
    let account = streamer_account_for_settings_account(settings.clone(), account_id.clone());
    let use_selected_account_form = use_form_values.clone().and_value(|| {
        v(v(web::text(account_id.clone().or_value(|| v(""))))
            == v(web::text(
                read!(active_streamer_settings_account_id).or_value(|| v("")),
            )))
    });
    let form_current_mmr = if use_selected_account_form.is_truthy() {
        v(control("streamerMmr")
            .prop("value")
            .or_value(|| v(0))
            .unchecked_into_f64())
    } else {
        v(0)
    };
    let current_mmr = if (form_current_mmr).gt(&v(0)) {
        builtin("Math").invoke(
            "max",
            &[
                v(0),
                builtin("Math").invoke("trunc", std::slice::from_ref(&form_current_mmr)),
            ],
        )
    } else {
        streamer_mmr_for_settings_account(settings.clone(), account_id.clone())
    };
    let form_goal_mmr = if use_selected_account_form.is_truthy() {
        v(control("streamerGoalMmr")
            .prop("value")
            .or_value(|| v(0))
            .unchecked_into_f64())
    } else {
        v(0)
    };
    let target_mmr = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v(form_goal_mmr
                    .clone()
                    .or_value(|| {
                        if account.is_truthy() {
                            account.prop("goalMmr")
                        } else {
                            settings.prop("streamerGoalMmr")
                        }
                    })
                    .or_value(|| v(0))
                    .unchecked_into_f64())],
            ),
        ],
    );
    let form_start_mmr = if use_selected_account_form.is_truthy() {
        v(control("streamerGoalStartMmr")
            .prop("value")
            .or_value(|| v(0))
            .unchecked_into_f64())
    } else {
        v(0)
    };
    let start_mmr = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v((if use_selected_account_form.is_truthy() {
                    form_start_mmr.clone()
                } else {
                    (if account.is_truthy() {
                        account.prop("goalStartMmr")
                    } else {
                        settings.prop("streamerGoalStartMmr")
                    })
                    .or_value(|| v(0))
                })
                .unchecked_into_f64())],
            ),
        ],
    );
    let goal_record = if account_id.is_truthy() {
        stats.prop("accountGoalRecords").prop(account_id.clone())
    } else {
        NULL
    };
    let wins = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v((if account_id.is_truthy() {
                    goal_record.prop("wins").coalesce(|| v(0))
                } else {
                    v(0)
                })
                .unchecked_into_f64())],
            ),
        ],
    );
    let losses = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v((if account_id.is_truthy() {
                    goal_record.prop("losses").coalesce(|| v(0))
                } else {
                    v(0)
                })
                .unchecked_into_f64())],
            ),
        ],
    );
    let total = wins.clone() + losses.clone();
    let win_rate = if (total).gt(&v(0)) {
        builtin("Math").invoke("round", &[((wins.clone() / total.clone()) * v(1000))]) / v(10)
    } else {
        NULL
    };
    let distance = target_mmr.clone() - start_mmr.clone();
    let gained = current_mmr.clone() - start_mmr.clone();
    let progress = if (target_mmr).gt(&v(0)) {
        if (distance).gt(&v(0)) {
            builtin("Math").invoke(
                "max",
                &[
                    v(0),
                    builtin("Math").invoke(
                        "min",
                        &[
                            v(100),
                            (builtin("Math").invoke(
                                "round",
                                &[((gained.clone() / distance.clone()) * v(1000))],
                            ) / v(10)),
                        ],
                    ),
                ],
            )
        } else {
            if (current_mmr).ge(&target_mmr) {
                v(100)
            } else {
                v(0)
            }
        }
    } else {
        v(0)
    };
    let remaining_mmr = if (target_mmr).gt(&v(0)) {
        builtin("Math").invoke("max", &[v(0), (target_mmr.clone() - current_mmr.clone())])
    } else {
        v(0)
    };
    let win_delta = builtin("Math").invoke(
        "max",
        &[
            v(1),
            builtin("Math").invoke(
                "trunc",
                &[v(settings
                    .prop("streamerMmrWinDelta")
                    .or_value(|| v(25))
                    .unchecked_into_f64())],
            ),
        ],
    );
    record([
        ("currentMmr", current_mmr.clone()),
        ("startMmr", start_mmr.clone()),
        ("targetMmr", target_mmr.clone()),
        ("remainingMmr", remaining_mmr.clone()),
        ("progress", progress.clone()),
        ("wins", wins.clone()),
        ("losses", losses.clone()),
        ("winRate", win_rate.clone()),
        (
            "requiredWins",
            (if (remaining_mmr).gt(&v(0)) {
                builtin("Math").invoke("ceil", &[(remaining_mmr.clone() / win_delta.clone())])
            } else {
                v(0)
            }),
        ),
    ])
}

pub(super) fn update_streamer_goal_reset_button(account_id: Value) -> Value {
    let account_id = account_id.default_arg(|| read!(active_streamer_settings_account_id));
    if !((control("resetStreamerGoalRecord")).is_truthy()) {
        return NONE;
    }
    let has_account =
        v((v(web::text(account_id.clone().or_value(|| v("")))).invoke("trim", &[])).is_truthy());
    control("resetStreamerGoalRecord").put("disabled", v(!(has_account.is_truthy())));
    NONE
}

pub(super) fn reset_streamer_goal_record_for_selected_account() -> Value {
    promise(async move {
        let account_id = v(web::text(
            read!(active_streamer_settings_account_id).or_value(|| v("")),
        ))
        .invoke("trim", &[]);
        if !(account_id.is_truthy()) {
            return Ok(NONE);
        }
        let next = wait(api(
            v("/api/streamer-stats/goal-reset"),
            record([("accountId", account_id.clone())]),
            NONE,
        ))
        .await?;
        write!(snapshot, next.clone());
        render(read!(snapshot));
        Ok(NONE)
    })
}

pub(super) fn apply_streamer_goal_preview(root: Value, goal: Value, settings: Value) -> Value {
    bindings::draw_goal(
        root.clone(),
        builtin("JSON").invoke("stringify", &[goal.clone().or_value(object)]),
        builtin("JSON").invoke("stringify", &[settings.clone().or_value(object)]),
    );
    NONE
}

pub(super) fn streamer_mmr_goal_style_from_settings(settings: Value) -> Value {
    let settings = settings.default_arg(object);
    let template = if (read!(streamer_mmr_goal_templates)
        .invoke("includes", &[settings.prop("streamerMmrGoalTemplate")]))
    .is_truthy()
    {
        settings.prop("streamerMmrGoalTemplate")
    } else {
        read!(streamer_mmr_goal_style_defaults).prop("template")
    };
    record([
        ("template", template.clone()),
        (
            "fillStart",
            normalize_goal_color(
                settings.prop("streamerMmrGoalFillStart"),
                read!(streamer_mmr_goal_style_defaults).prop("fillStart"),
            ),
        ),
        (
            "fillEnd",
            normalize_goal_color(
                settings.prop("streamerMmrGoalFillEnd"),
                read!(streamer_mmr_goal_style_defaults).prop("fillEnd"),
            ),
        ),
        (
            "track",
            normalize_goal_color(
                settings.prop("streamerMmrGoalTrack"),
                read!(streamer_mmr_goal_style_defaults).prop("track"),
            ),
        ),
        (
            "accent",
            normalize_goal_color(
                settings.prop("streamerMmrGoalAccent"),
                read!(streamer_mmr_goal_style_defaults).prop("accent"),
            ),
        ),
        (
            "text",
            normalize_goal_color(
                settings.prop("streamerMmrGoalText"),
                read!(streamer_mmr_goal_style_defaults).prop("text"),
            ),
        ),
        (
            "barHeight",
            clamp_goal_int(
                settings.prop("streamerMmrGoalBarHeight"),
                v(8),
                v(64),
                read!(streamer_mmr_goal_style_defaults).prop("barHeight"),
            ),
        ),
        (
            "barRadius",
            clamp_goal_int(
                settings.prop("streamerMmrGoalBarRadius"),
                v(0),
                v(40),
                read!(streamer_mmr_goal_style_defaults).prop("barRadius"),
            ),
        ),
        (
            "glow",
            clamp_goal_int(
                settings.prop("streamerMmrGoalGlow"),
                v(0),
                v(30),
                read!(streamer_mmr_goal_style_defaults).prop("glow"),
            ),
        ),
        (
            "animationSpeed",
            clamp_goal_number(
                settings.prop("streamerMmrGoalAnimationSpeed"),
                v(0.25),
                v(3),
                read!(streamer_mmr_goal_style_defaults).prop("animationSpeed"),
            ),
        ),
        (
            "paddingTop",
            clamp_goal_int(
                settings.prop("streamerMmrGoalPaddingTop"),
                v(0),
                v(48),
                read!(streamer_mmr_goal_style_defaults).prop("paddingTop"),
            ),
        ),
        (
            "paddingRight",
            clamp_goal_int(
                settings.prop("streamerMmrGoalPaddingRight"),
                v(0),
                v(48),
                read!(streamer_mmr_goal_style_defaults).prop("paddingRight"),
            ),
        ),
        (
            "paddingBottom",
            clamp_goal_int(
                settings.prop("streamerMmrGoalPaddingBottom"),
                v(0),
                v(48),
                read!(streamer_mmr_goal_style_defaults).prop("paddingBottom"),
            ),
        ),
        (
            "paddingLeft",
            clamp_goal_int(
                settings.prop("streamerMmrGoalPaddingLeft"),
                v(0),
                v(48),
                read!(streamer_mmr_goal_style_defaults).prop("paddingLeft"),
            ),
        ),
        (
            "animated",
            v(settings.prop("streamerMmrGoalAnimated") != v(false)),
        ),
        (
            "startPrefix",
            normalize_goal_text_part(
                settings.prop("streamerMmrGoalStartPrefix"),
                read!(streamer_mmr_goal_style_defaults).prop("startPrefix"),
            ),
        ),
        (
            "startSuffix",
            normalize_goal_text_part(
                settings.prop("streamerMmrGoalStartSuffix"),
                read!(streamer_mmr_goal_style_defaults).prop("startSuffix"),
            ),
        ),
        (
            "currentPrefix",
            normalize_goal_text_part(
                settings.prop("streamerMmrGoalCurrentPrefix"),
                read!(streamer_mmr_goal_style_defaults).prop("currentPrefix"),
            ),
        ),
        (
            "currentSuffix",
            normalize_goal_text_part(
                settings.prop("streamerMmrGoalCurrentSuffix"),
                read!(streamer_mmr_goal_style_defaults).prop("currentSuffix"),
            ),
        ),
        (
            "targetPrefix",
            normalize_goal_text_part(
                settings.prop("streamerMmrGoalTargetPrefix"),
                read!(streamer_mmr_goal_style_defaults).prop("targetPrefix"),
            ),
        ),
        (
            "targetSuffix",
            normalize_goal_text_part(
                settings.prop("streamerMmrGoalTargetSuffix"),
                read!(streamer_mmr_goal_style_defaults).prop("targetSuffix"),
            ),
        ),
        (
            "deltaPrefix",
            normalize_goal_text_part(
                settings.prop("streamerMmrGoalDeltaPrefix"),
                read!(streamer_mmr_goal_style_defaults).prop("deltaPrefix"),
            ),
        ),
        (
            "deltaSuffix",
            normalize_goal_text_part(
                settings.prop("streamerMmrGoalDeltaSuffix"),
                read!(streamer_mmr_goal_style_defaults).prop("deltaSuffix"),
            ),
        ),
        (
            "customCss",
            normalize_goal_custom_css(settings.prop("streamerMmrGoalCustomCss")),
        ),
    ])
}

pub(super) fn normalize_goal_text_part(value: Value, fallback: Value) -> Value {
    let fallback = fallback.default_arg(|| v(""));
    v(web::text(
        value
            .clone()
            .coalesce(|| fallback.clone())
            .coalesce(|| v("")),
    ))
    .invoke("slice", &[v(0), v(24)])
}

pub(super) fn normalize_goal_custom_css(value: Value) -> Value {
    v(web::text(value.clone().or_value(|| v("")))).invoke("slice", &[v(0), v(8000)])
}

pub(super) fn streamer_overlay_goal_preview_state(stats: Value, settings: Value) -> Value {
    let live_goal = stats.prop("mmrGoal");
    if live_goal.is_truthy()
        && (v(live_goal
            .prop("targetMmr")
            .or_value(|| v(0))
            .unchecked_into_f64()))
        .gt(&v(0))
    {
        return record([
            (
                "currentMmr",
                builtin("Math").invoke(
                    "max",
                    &[
                        v(0),
                        builtin("Math").invoke(
                            "trunc",
                            &[v(live_goal
                                .prop("currentMmr")
                                .or_value(|| v(0))
                                .unchecked_into_f64())],
                        ),
                    ],
                ),
            ),
            (
                "targetMmr",
                builtin("Math").invoke(
                    "max",
                    &[
                        v(0),
                        builtin("Math").invoke(
                            "trunc",
                            &[v(live_goal
                                .prop("targetMmr")
                                .or_value(|| v(0))
                                .unchecked_into_f64())],
                        ),
                    ],
                ),
            ),
            (
                "remainingMmr",
                builtin("Math").invoke(
                    "max",
                    &[
                        v(0),
                        builtin("Math").invoke(
                            "trunc",
                            &[v(live_goal
                                .prop("remainingMmr")
                                .or_value(|| v(0))
                                .unchecked_into_f64())],
                        ),
                    ],
                ),
            ),
            (
                "progress",
                builtin("Math").invoke(
                    "max",
                    &[
                        v(0),
                        builtin("Math").invoke(
                            "min",
                            &[
                                v(100),
                                v(live_goal
                                    .prop("progress")
                                    .or_value(|| v(0))
                                    .unchecked_into_f64()),
                            ],
                        ),
                    ],
                ),
            ),
            (
                "wins",
                builtin("Math").invoke(
                    "max",
                    &[
                        v(0),
                        builtin("Math").invoke(
                            "trunc",
                            &[v(live_goal
                                .prop("wins")
                                .or_value(|| v(0))
                                .unchecked_into_f64())],
                        ),
                    ],
                ),
            ),
            (
                "losses",
                builtin("Math").invoke(
                    "max",
                    &[
                        v(0),
                        builtin("Math").invoke(
                            "trunc",
                            &[v(live_goal
                                .prop("losses")
                                .or_value(|| v(0))
                                .unchecked_into_f64())],
                        ),
                    ],
                ),
            ),
            (
                "winRate",
                (if (live_goal.prop("winRate") == NULL) || (live_goal.prop("winRate") == NONE) {
                    NULL
                } else {
                    v(live_goal.prop("winRate").unchecked_into_f64())
                }),
            ),
            (
                "requiredWins",
                builtin("Math").invoke(
                    "max",
                    &[
                        v(0),
                        builtin("Math").invoke(
                            "trunc",
                            &[v(live_goal
                                .prop("requiredWins")
                                .or_value(|| v(0))
                                .unchecked_into_f64())],
                        ),
                    ],
                ),
            ),
        ]);
    }
    let fallback_account =
        if (builtin("Array").invoke("isArray", &[settings.prop("streamerAccounts")])).is_truthy() {
            settings
                .prop("streamerAccounts")
                .prop(v(0))
                .prop("accountId")
        } else {
            v("")
        };
    let account_id = stats
        .prop("streamerAccountId")
        .or_value(|| stats.prop("lastStreamerAccountId"))
        .or_value(|| fallback_account.clone());
    streamer_goal_preview_state(
        stats.clone().or_value(object),
        settings.clone().or_value(object),
        if account_id.is_truthy() {
            v(web::text(account_id.clone()))
        } else {
            v("")
        },
        record([("useFormValues", v(false))]),
    )
}

pub(super) fn normalize_streamer_win_loss_position(value: Value, fallback: Value) -> Value {
    let fallback = fallback.default_arg(|| v("left"));
    if (list(&[v("left"), v("right"), v("bottom"), v("top")])
        .invoke("includes", std::slice::from_ref(&value)))
    .is_truthy()
    {
        value.clone()
    } else {
        fallback.clone()
    }
}

pub(super) fn normalize_goal_color(value: Value, fallback: Value) -> Value {
    let text = v(web::text(value.clone().or_value(|| v("")))).invoke("trim", &[]);
    if (v(js_sys::RegExp::new("^#[0-9a-f]{6}$", "i")).invoke("test", std::slice::from_ref(&text)))
        .is_truthy()
    {
        text.invoke("toLowerCase", &[])
    } else {
        fallback.clone()
    }
}

pub(super) fn clamp_goal_int(value: Value, min: Value, max: Value, fallback: Value) -> Value {
    let number = v(value.unchecked_into_f64());
    if !((builtin("Number").invoke("isFinite", std::slice::from_ref(&number))).is_truthy()) {
        return fallback.clone();
    }
    builtin("Math").invoke(
        "max",
        &[
            min.clone(),
            builtin("Math").invoke(
                "min",
                &[
                    max.clone(),
                    builtin("Math").invoke("trunc", std::slice::from_ref(&number)),
                ],
            ),
        ],
    )
}

pub(super) fn clamp_goal_number(value: Value, min: Value, max: Value, fallback: Value) -> Value {
    let number = v(value.unchecked_into_f64());
    if !((builtin("Number").invoke("isFinite", std::slice::from_ref(&number))).is_truthy()) {
        return fallback.clone();
    }
    builtin("Math").invoke(
        "max",
        &[
            min.clone(),
            builtin("Math").invoke("min", &[max.clone(), number.clone()]),
        ],
    )
}

pub(super) fn streamer_preview_medal(
    stats: Value,
    settings: Value,
    account_id: Value,
    mmr: Value,
) -> Value {
    let overlay_account_id = v(web::text(
        stats
            .prop("streamerAccountId")
            .or_value(|| stats.prop("lastStreamerAccountId"))
            .or_value(|| v("")),
    ))
    .invoke("trim", &[]);
    if ((account_id.is_truthy() && (account_id == overlay_account_id))
        && (settings.prop("streamerMedalSource") != v("mmr")))
        && (stats.prop("medal").prop("source") == v("account"))
    {
        return stats.prop("medal");
    }
    if ((settings.prop("streamerMedalSource") == v("account"))
        && (account_id == overlay_account_id))
        && !(mmr.is_truthy())
    {
        return stats.prop("medal").or_value(|| NULL);
    }
    let medal = rank_medal_from_mmr_preview(mmr.clone());
    if medal.is_truthy() {
        object()
            .extend_props(medal.clone())
            .with("id", medal.prop("medal"))
            .with("source", v("mmr"))
    } else {
        NULL
    }
}

pub(super) fn rank_medal_from_mmr_preview(mmr: Value) -> Value {
    let value = v(mmr.unchecked_into_f64());
    if !((builtin("Number").invoke("isFinite", std::slice::from_ref(&value))).is_truthy())
        || (value).lt(&v(0))
    {
        return NULL;
    }
    if (value).le(&v(0)) {
        return record([
            ("medal", v("calibration")),
            ("name", v("Calibration")),
            ("minMmr", v(0)),
            ("stars", v(0)),
        ]);
    }
    let mut current = read!(preview_rank_medal_thresholds).prop(v(1));
    for threshold in web::items(&read!(preview_rank_medal_thresholds).invoke("slice", &[v(1)])) {
        {
            if (value).ge(&threshold.prop("minMmr")) {
                current = threshold.clone();
            }
        }
    }
    let stars = if (!((current.prop("starStep")).is_truthy()) || (current.prop("medal")).le(&v(0)))
        || (current.prop("medal")).ge(&v(8))
    {
        v(0)
    } else {
        builtin("Math").invoke(
            "min",
            &[
                builtin("Math").invoke(
                    "max",
                    &[
                        (builtin("Math").invoke(
                            "floor",
                            &[((value.clone() - current.prop("minMmr"))
                                / current.prop("starStep"))],
                        ) + v(1)),
                        v(1),
                    ],
                ),
                v(5),
            ],
        )
    };
    object()
        .extend_props(current.clone())
        .with("stars", stars.clone())
}
