//! Positions in the local dashboard.
use super::*;
pub(super) fn set_overlay_position_controls(positions: Value) -> Value {
    let normalized_positions = normalize_overlay_positions_for_form(positions.clone());
    for key in web::items(&read!(overlay_position_keys)) {
        {
            let offset = normalize_overlay_offset(normalized_positions.prop(key.clone()));
            let box_ = read!(overlay_preview_boxes).prop(key.clone());
            let x_input = read!(els).prop(v(format!("{}X", web::text(key.clone()))));
            let y_input = read!(els).prop(v(format!("{}Y", web::text(key.clone()))));
            if !(box_.is_truthy()) {
                continue;
            }
            let base = overlay_visual_base(box_.clone());
            let range = overlay_position_range(box_.clone());
            if x_input.is_truthy() {
                x_input.put("min", v("0"));
                x_input.put("max", v(web::text(range.prop("maxX"))));
                set_input_value(
                    x_input.clone(),
                    clamp_number(
                        base.prop("left") + offset.prop("x"),
                        v(0),
                        range.prop("maxX"),
                        base.prop("left"),
                    ),
                );
            }
            if y_input.is_truthy() {
                y_input.put("min", v("0"));
                y_input.put("max", v(web::text(range.prop("maxY"))));
                set_input_value(
                    y_input.clone(),
                    clamp_number(
                        base.prop("top") + offset.prop("y"),
                        v(0),
                        range.prop("maxY"),
                        base.prop("top"),
                    ),
                );
            }
        }
    }
    render_overlay_position_previews();
    NONE
}

pub(super) fn overlay_positions_from_form() -> Value {
    builtin("Object").invoke(
        "fromEntries",
        &[read!(overlay_position_keys).map_items(|key, _| {
            let box_ = read!(overlay_preview_boxes).prop(key.clone()).or_value(|| {
                record([
                    ("left", v(0)),
                    ("top", v(0)),
                    ("width", v(0)),
                    ("height", v(0)),
                ])
            });
            let base = overlay_visual_base(box_.clone());
            let range = overlay_position_range(box_.clone());
            let x = clamp_number(
                read!(els)
                    .prop(v(format!("{}X", web::text(key.clone()))))
                    .prop("value"),
                v(0),
                range.prop("maxX"),
                base.prop("left"),
            );
            let y = clamp_number(
                read!(els)
                    .prop(v(format!("{}Y", web::text(key.clone()))))
                    .prop("value"),
                v(0),
                range.prop("maxY"),
                base.prop("top"),
            );
            list(&[
                key.clone(),
                record([
                    ("x", (x.clone() - base.prop("left"))),
                    ("y", (y.clone() - base.prop("top"))),
                ]),
            ])
        })],
    )
}

pub(super) fn normalize_overlay_positions_for_form(positions: Value) -> Value {
    let source = if positions.is_truthy() && (positions.js_typeof() == v("object")) {
        positions.clone()
    } else {
        object()
    };
    let legacy_mmr_goal = normalize_overlay_offset(source.prop("streamerMmrGoal"));
    object()
        .extend_props(source.clone())
        .with(
            "streamerMmrGoalMenu",
            if (source.prop("streamerMmrGoalMenu")).is_truthy() {
                normalize_overlay_offset(source.prop("streamerMmrGoalMenu"))
            } else {
                legacy_mmr_goal.clone()
            },
        )
        .with(
            "streamerMmrGoalGame",
            if (source.prop("streamerMmrGoalGame")).is_truthy() {
                normalize_overlay_offset(source.prop("streamerMmrGoalGame"))
            } else {
                legacy_mmr_goal.clone()
            },
        )
}

pub(super) fn overlay_visual_base(box_: Value) -> Value {
    let anchor = box_
        .prop("anchor")
        .or_value(|| record([("x", v(0)), ("y", v(0))]));
    record([
        (
            "left",
            (v(box_.prop("left").or_value(|| v(0)).unchecked_into_f64())
                + v(anchor.prop("x").or_value(|| v(0)).unchecked_into_f64())),
        ),
        (
            "top",
            (v(box_.prop("top").or_value(|| v(0)).unchecked_into_f64())
                + v(anchor.prop("y").or_value(|| v(0)).unchecked_into_f64())),
        ),
    ])
}

pub(super) fn overlay_position_range(box_: Value) -> Value {
    let visible = box_.prop("visible").or_value(|| {
        record([
            ("width", box_.prop("width").or_value(|| v(0))),
            ("height", box_.prop("height").or_value(|| v(0))),
        ])
    });
    record([
        (
            "maxX",
            builtin("Math").invoke(
                "max",
                &[
                    v(0),
                    builtin("Math").invoke(
                        "trunc",
                        &[(v(1920)
                            - v(visible.prop("width").or_value(|| v(0)).unchecked_into_f64()))],
                    ),
                ],
            ),
        ),
        (
            "maxY",
            builtin("Math").invoke(
                "max",
                &[
                    v(0),
                    builtin("Math").invoke(
                        "trunc",
                        &[(v(1080)
                            - v(visible
                                .prop("height")
                                .or_value(|| v(0))
                                .unchecked_into_f64()))],
                    ),
                ],
            ),
        ),
    ])
}

pub(super) fn normalize_overlay_offset(value: Value) -> Value {
    let source = if value.is_truthy() && (value.js_typeof() == v("object")) {
        value.clone()
    } else {
        object()
    };
    record([
        (
            "x",
            clamp_number(
                source.prop("x"),
                v(-(v(1920)).unchecked_into_f64()),
                v(1920),
                v(0),
            ),
        ),
        (
            "y",
            clamp_number(
                source.prop("y"),
                v(-(v(1080)).unchecked_into_f64()),
                v(1080),
                v(0),
            ),
        ),
    ])
}

pub(super) fn clamp_number(value: Value, min: Value, max: Value, fallback: Value) -> Value {
    let fallback = fallback.default_arg(|| v(0));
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

pub(super) fn render_overlay_position_previews() -> Value {
    let positions = overlay_positions_from_form();
    let background = control("overlayPreviewBackground")
        .prop("value")
        .or_value(|| v("screenshot"));
    if (control("overlayPositionTarget")).is_truthy()
        && (control("overlayPositionTarget").prop("value") != read!(active_overlay_position_key))
    {
        control("overlayPositionTarget").put("value", read!(active_overlay_position_key));
    }
    for key in web::items(&read!(overlay_position_keys)) {
        {
            let card = builtin("document").invoke(
                "querySelector",
                &[v(format!(
                    "[data-position-preview=\"{}\"]",
                    web::text(key.clone())
                ))],
            );
            let preview = card.invoke("querySelector", &[v(".overlay-position-preview")]);
            let item = card.invoke("querySelector", &[v(".overlay-position-item")]);
            let box_ = if (is_streamer_mmr_goal_position_key(key.clone())).is_truthy() {
                streamer_mmr_goal_preview_box(protection_match_intel_from_form(), key.clone())
            } else {
                read!(overlay_preview_boxes).prop(key.clone())
            };
            if (!(preview.is_truthy()) || !(item.is_truthy())) || !(box_.is_truthy()) {
                continue;
            }
            card.put("hidden", v(key != read!(active_overlay_position_key)));
            if (card.prop("hidden")).is_truthy() {
                continue;
            }
            if (is_streamer_mmr_goal_position_key(key.clone())).is_truthy() {
                render_streamer_goal_preview(
                    read!(snapshot)
                        .prop("state")
                        .prop("streamerStats")
                        .or_value(object),
                    protection_match_intel_from_form(),
                    read!(active_streamer_settings_account_id),
                );
            }
            let offset = normalize_overlay_offset(positions.prop(key.clone()));
            let base = overlay_visual_base(box_.clone());
            let range = overlay_position_range(box_.clone());
            let anchor = box_
                .prop("anchor")
                .or_value(|| record([("x", v(0)), ("y", v(0))]));
            let x = clamp_number(
                base.prop("left") + offset.prop("x"),
                v(0),
                range.prop("maxX"),
                base.prop("left"),
            );
            let y = clamp_number(
                base.prop("top") + offset.prop("y"),
                v(0),
                range.prop("maxY"),
                base.prop("top"),
            );
            let preview_scale = (preview.prop("clientWidth") / v(1920)).or_value(|| v(0));
            preview.prop("style").invoke(
                "setProperty",
                &[
                    v("--preview-scale"),
                    v(web::text(preview_scale.clone().or_value(|| v(0.5)))),
                ],
            );
            card.prop("style").invoke(
                "setProperty",
                &[
                    v("--preview-height"),
                    v(format!(
                        "{}px",
                        web::text(preview.prop("clientHeight").or_value(|| v(260)))
                    )),
                ],
            );
            preview.prop("dataset").put("bg", background.clone());
            item.prop("style").put(
                "left",
                v(format!(
                    "{}px",
                    web::text(
                        (x.clone() - v(anchor.prop("x").or_value(|| v(0)).unchecked_into_f64()))
                            * preview_scale.clone()
                    )
                )),
            );
            item.prop("style").put(
                "top",
                v(format!(
                    "{}px",
                    web::text(
                        (y.clone() - v(anchor.prop("y").or_value(|| v(0)).unchecked_into_f64()))
                            * (preview.prop("clientHeight") / v(1080)).or_value(|| v(0))
                    )
                )),
            );
            item.prop("style").put(
                "width",
                v(format!(
                    "{}px",
                    web::text(box_.prop("width") * preview_scale.clone())
                )),
            );
            item.prop("style").put(
                "height",
                v(format!(
                    "{}px",
                    web::text(
                        box_.prop("height")
                            * (preview.prop("clientHeight") / v(1080)).or_value(|| v(0))
                    )
                )),
            );
            let x_output = read!(els).prop(v(format!("{}XValue", web::text(key.clone()))));
            let y_output = read!(els).prop(v(format!("{}YValue", web::text(key.clone()))));
            if x_output.is_truthy() {
                x_output.put("textContent", v(web::text(x.clone())));
            }
            if y_output.is_truthy() {
                y_output.put("textContent", v(web::text(y.clone())));
            }
        }
    }
    NONE
}

pub(super) fn schedule_overlay_position_save() -> Value {
    builtin("clearTimeout").call(&[read!(overlay_position_save_timer)]);
    write!(
        overlay_position_save_timer,
        builtin("setTimeout").call(&[
            {
                callback0(move || {
                    save_protection(record([("matchIntel", protection_match_intel_from_form())]))
                        .invoke(
                            "catch",
                            &[{
                                callback1(move |error| {
                                    builtin("console").invoke(
                                        "error",
                                        &[v("Overlay position save failed"), error.clone()],
                                    )
                                })
                            }],
                        );
                    NONE
                })
            },
            v(250)
        ])
    );
    NONE
}

pub(super) fn streamer_goal_match_intel_patch_from_form() -> Value {
    object()
        .extend_props(builtin("JSON").invoke("parse", &[bindings::read_settings(v("goal"))]))
        .with("streamerAccounts", streamer_accounts_from_form())
}

pub(super) fn apply_pending_streamer_goal_match_intel(match_intel: Value) -> Value {
    if !((read!(pending_streamer_goal_match_intel)).is_truthy()) {
        return match_intel.clone();
    }
    object()
        .extend_props(match_intel.clone())
        .extend_props(read!(pending_streamer_goal_match_intel))
        .with(
            "streamerAccounts",
            read!(pending_streamer_goal_match_intel)
                .prop("streamerAccounts")
                .or_value(|| match_intel.prop("streamerAccounts")),
        )
}

pub(super) fn mark_pending_streamer_goal_match_intel() -> Value {
    write!(
        pending_streamer_goal_match_intel,
        streamer_goal_match_intel_patch_from_form()
    );
    write!(
        streamer_goal_save_revision,
        read!(streamer_goal_save_revision) + v(1)
    );
    read!(streamer_goal_save_revision)
}

pub(super) fn schedule_streamer_goal_settings_save(delay: Value) -> Value {
    let delay = delay.default_arg(|| v(250));
    mark_pending_streamer_goal_match_intel();
    builtin("clearTimeout").call(&[read!(streamer_goal_style_save_timer)]);
    write!(
        streamer_goal_style_save_timer,
        builtin("setTimeout").call(&[
            {
                callback0(move || {
                    flush_streamer_goal_settings_save().invoke(
                        "catch",
                        &[{
                            callback1(move |error| {
                                builtin("console").invoke(
                                    "error",
                                    &[v("Streamer goal settings save failed"), error.clone()],
                                )
                            })
                        }],
                    );
                    NONE
                })
            },
            delay.clone()
        ])
    );
    NONE
}

pub(super) fn flush_streamer_goal_settings_save() -> Value {
    promise(async move {
        let revision = mark_pending_streamer_goal_match_intel();
        builtin("clearTimeout").call(&[read!(streamer_goal_style_save_timer)]);
        wait(save_protection(record([(
            "matchIntel",
            protection_match_intel_from_form(),
        )])))
        .await?;
        if revision == read!(streamer_goal_save_revision) {
            write!(pending_streamer_goal_match_intel, NULL);
        }
        Ok(NONE)
    })
}

pub(super) fn is_streamer_mmr_goal_position_key(key: Value) -> Value {
    v(key == v("streamerMmrGoalMenu")).or_value(|| v(key == v("streamerMmrGoalGame")))
}

pub(super) fn streamer_mmr_goal_preview_box(settings: Value, key: Value) -> Value {
    let key = key.default_arg(|| v("streamerMmrGoalGame"));
    let base = read!(overlay_preview_boxes)
        .prop(key.clone())
        .or_value(|| read!(overlay_preview_boxes).prop("streamerMmrGoalGame"));
    let style = streamer_mmr_goal_style_from_settings(settings.clone().or_value(object));
    let width = builtin("Math").invoke(
        "max",
        &[
            v(300),
            ((((base.prop("width") + style.prop("paddingLeft"))
                - read!(streamer_mmr_goal_style_defaults).prop("paddingLeft"))
                + style.prop("paddingRight"))
                - read!(streamer_mmr_goal_style_defaults).prop("paddingRight")),
        ],
    );
    let height = builtin("Math").invoke(
        "max",
        &[
            v(48),
            ((((((base.prop("height") + style.prop("barHeight"))
                - read!(streamer_mmr_goal_style_defaults).prop("barHeight"))
                + style.prop("paddingTop"))
                - read!(streamer_mmr_goal_style_defaults).prop("paddingTop"))
                + style.prop("paddingBottom"))
                - read!(streamer_mmr_goal_style_defaults).prop("paddingBottom")),
        ],
    );
    object()
        .extend_props(base.clone())
        .with("width", width.clone())
        .with("height", height.clone())
        .with(
            "visible",
            object()
                .extend_props(base.prop("visible"))
                .with("width", width.clone())
                .with("height", height.clone()),
        )
}

pub(super) fn schedule_streamer_goal_style_save() -> Value {
    schedule_streamer_goal_settings_save(v(250));
    NONE
}

pub(super) fn insert_streamer_goal_css(text: Value) -> Value {
    let textarea = control("streamerMmrGoalCustomCss");
    if !(textarea.is_truthy()) || !(text.is_truthy()) {
        return NONE;
    }
    let current_value = textarea.prop("value").or_value(|| v(""));
    let start =
        if (builtin("Number").invoke("isFinite", &[textarea.prop("selectionStart")])).is_truthy() {
            textarea.prop("selectionStart")
        } else {
            current_value.prop("length")
        };
    let end =
        if (builtin("Number").invoke("isFinite", &[textarea.prop("selectionEnd")])).is_truthy() {
            textarea.prop("selectionEnd")
        } else {
            start.clone()
        };
    let needs_spacing = v((current_value.prop("length")).gt(&v(0)))
        .and_value(|| v((start).gt(&v(0))))
        .and_value(|| {
            v(!((current_value
                .invoke("slice", &[v(0), start.clone()])
                .invoke("endsWith", &[v("\n\n")]))
            .is_truthy()))
        });
    let insert_text = v(format!(
        "{}{}",
        web::text(if needs_spacing.is_truthy() {
            v("\n\n")
        } else {
            v("")
        }),
        web::text(text.clone())
    ));
    textarea.put(
        "value",
        v(format!(
            "{}{}{}",
            web::text(current_value.invoke("slice", &[v(0), start.clone()])),
            web::text(insert_text.clone()),
            web::text(current_value.invoke("slice", std::slice::from_ref(&end)))
        )),
    );
    let cursor = start.clone() + insert_text.prop("length");
    textarea.invoke("focus", &[]);
    textarea.invoke("setSelectionRange", &[cursor.clone(), cursor.clone()]);
    textarea.invoke(
        "dispatchEvent",
        &[construct(
            "Event",
            &[v("input"), record([("bubbles", v(true))])],
        )],
    );
    NONE
}

pub(super) fn update_streamer_goal_style_outputs() -> Value {
    if (control("streamerMmrGoalBarHeightValue")).is_truthy() {
        control("streamerMmrGoalBarHeightValue").put(
            "textContent",
            v(web::text(
                control("streamerMmrGoalBarHeight")
                    .prop("value")
                    .or_value(|| read!(streamer_mmr_goal_style_defaults).prop("barHeight")),
            )),
        );
    }
    if (control("streamerMmrGoalBarRadiusValue")).is_truthy() {
        control("streamerMmrGoalBarRadiusValue").put(
            "textContent",
            v(web::text(
                control("streamerMmrGoalBarRadius")
                    .prop("value")
                    .or_value(|| read!(streamer_mmr_goal_style_defaults).prop("barRadius")),
            )),
        );
    }
    if (control("streamerMmrGoalGlowValue")).is_truthy() {
        control("streamerMmrGoalGlowValue").put(
            "textContent",
            v(web::text(
                control("streamerMmrGoalGlow")
                    .prop("value")
                    .or_value(|| read!(streamer_mmr_goal_style_defaults).prop("glow")),
            )),
        );
    }
    if (control("streamerMmrGoalAnimationSpeedValue")).is_truthy() {
        let speed = clamp_goal_number(
            control("streamerMmrGoalAnimationSpeed").prop("value"),
            v(0.25),
            v(3),
            read!(streamer_mmr_goal_style_defaults).prop("animationSpeed"),
        );
        control("streamerMmrGoalAnimationSpeedValue").put(
            "textContent",
            v(format!(
                "{}x",
                web::text(v(speed.invoke("toFixed", &[v(2)]).unchecked_into_f64()))
            )),
        );
    }
    list(&[
        list(&[v("PaddingTop"), v("paddingTop")]),
        list(&[v("PaddingRight"), v("paddingRight")]),
        list(&[v("PaddingBottom"), v("paddingBottom")]),
        list(&[v("PaddingLeft"), v("paddingLeft")]),
    ])
    .each(|entry_0, _| {
        let element_key = entry_0.prop(0);
        let default_key = entry_0.prop(1);
        let output = read!(els).prop(v(format!(
            "streamerMmrGoal{}Value",
            web::text(element_key.clone())
        )));
        let input = read!(els).prop(v(format!(
            "streamerMmrGoal{}",
            web::text(element_key.clone())
        )));
        if output.is_truthy() {
            output.put(
                "textContent",
                v(format!(
                    "{}px",
                    web::text(input.prop("value").or_value(|| {
                        read!(streamer_mmr_goal_style_defaults).prop(default_key.clone())
                    }))
                )),
            );
        }
        NONE
    });
    NONE
}

pub(super) fn country_flag_emoji(code: Value) -> Value {
    let normalized = normalize_country_code(code.clone());
    if !(normalized.is_truthy()) {
        return v("");
    }
    {
        let mut entries = Vec::new();
        entries.extend(web::items(&normalized.clone()));
        list(&entries)
    }
    .map_items(|char, _| {
        builtin("String").invoke(
            "fromCodePoint",
            &[(v(127397) + char.invoke("charCodeAt", &[v(0)]))],
        )
    })
    .invoke("join", &[v("")])
}
