//! Account editor in the local dashboard.
use super::*;
pub(super) fn render_streamer_accounts(
    accounts: Value,
    stats: Value,
    selected_account_id: Value,
) -> Value {
    let selected_account_id = selected_account_id.default_arg(|| v(""));
    control("streamerAccountRows").put("innerHTML", v(""));
    let current_account_id = v(web::text(
        stats.prop("streamerAccountId").or_value(|| v("")),
    ))
    .invoke("trim", &[]);
    let sessions = stats.prop("accountSessions").or_value(object);
    let mut row_count = v(0);
    for account in web::items(
        &(if (builtin("Array").invoke("isArray", std::slice::from_ref(&accounts))).is_truthy() {
            accounts.clone()
        } else {
            list(&[])
        }),
    ) {
        {
            let account_id =
                v(web::text(account.prop("accountId").or_value(|| v("")))).invoke("trim", &[]);
            if !(account_id.is_truthy()) {
                continue;
            }
            let session = sessions.prop(account_id.clone()).or_value(object);
            let row = builtin("document").invoke("createElement", &[v("div")]);
            row.put("className", v("streamer-account-row"));
            row.prop("dataset").put("accountId", account_id.clone());
            row.prop("dataset").put(
                "label",
                v(web::text(account.prop("label").or_value(|| v("")))).invoke("trim", &[]),
            );
            row.prop("dataset").put(
                "mmr",
                if (builtin("Number")
                    .invoke("isFinite", &[v(account.prop("mmr").unchecked_into_f64())]))
                .is_truthy()
                {
                    v(web::text(builtin("Math").invoke(
                        "trunc",
                        &[v(account.prop("mmr").unchecked_into_f64())],
                    )))
                } else {
                    v("0")
                },
            );
            row.prop("dataset").put(
                "goalMmr",
                if (builtin("Number").invoke(
                    "isFinite",
                    &[v(account.prop("goalMmr").unchecked_into_f64())],
                ))
                .is_truthy()
                {
                    v(web::text(builtin("Math").invoke(
                        "trunc",
                        &[v(account.prop("goalMmr").unchecked_into_f64())],
                    )))
                } else {
                    v("0")
                },
            );
            row.prop("dataset").put(
                "goalStartMmr",
                if (builtin("Number").invoke(
                    "isFinite",
                    &[v(account.prop("goalStartMmr").unchecked_into_f64())],
                ))
                .is_truthy()
                {
                    v(web::text(builtin("Math").invoke(
                        "trunc",
                        &[v(account.prop("goalStartMmr").unchecked_into_f64())],
                    )))
                } else {
                    v("0")
                },
            );
            row.prop("dataset").put(
                "current",
                if account_id == current_account_id {
                    v("true")
                } else {
                    v("false")
                },
            );
            row.prop("dataset").put(
                "selected",
                if account_id == v(web::text(selected_account_id.clone().or_value(|| v("")))) {
                    v("true")
                } else {
                    v("false")
                },
            );
            let current = builtin("document").invoke("createElement", &[v("span")]);
            current.put("className", v("streamer-account-current"));
            current.put(
                "textContent",
                if account_id == current_account_id {
                    t(v("streamerAccountCurrentBadge"))
                } else {
                    v("-")
                },
            );
            let id = builtin("document").invoke("createElement", &[v("span")]);
            id.put("className", v("streamer-account-id"));
            id.put("textContent", account_id.clone());
            let label = builtin("document").invoke("createElement", &[v("span")]);
            label.put("className", v("streamer-account-label"));
            label.put(
                "textContent",
                row.prop("dataset").prop("label").or_value(|| v("-")),
            );
            let mmr = builtin("document").invoke("createElement", &[v("span")]);
            mmr.put("className", v("streamer-account-mmr"));
            mmr.put(
                "textContent",
                if (v(row.prop("dataset").prop("mmr").unchecked_into_f64())).gt(&v(0)) {
                    row.prop("dataset").prop("mmr")
                } else {
                    v("-")
                },
            );
            let wl = builtin("document").invoke("createElement", &[v("span")]);
            wl.put("className", v("streamer-account-session"));
            wl.put(
                "textContent",
                v(format!(
                    "{}-{}",
                    web::text(session.prop("wins").or_value(|| v(0))),
                    web::text(session.prop("losses").or_value(|| v(0)))
                )),
            );
            let actions = builtin("document").invoke("createElement", &[v("div")]);
            actions.put("className", v("streamer-account-actions"));
            let edit = builtin("document").invoke("createElement", &[v("button")]);
            edit.put("type", v("button"));
            edit.prop("dataset")
                .put("action", v("edit-streamer-account"));
            edit.put("textContent", t(v("editStreamerAccount")));
            let remove = builtin("document").invoke("createElement", &[v("button")]);
            remove.put("type", v("button"));
            remove
                .prop("dataset")
                .put("action", v("remove-streamer-account"));
            remove.put("textContent", t(v("removeStreamerAccount")));
            actions.invoke("append", &[edit.clone(), remove.clone()]);
            row.invoke(
                "append",
                &[
                    current.clone(),
                    id.clone(),
                    label.clone(),
                    mmr.clone(),
                    wl.clone(),
                    actions.clone(),
                ],
            );
            control("streamerAccountRows").invoke("append", std::slice::from_ref(&row));
            row_count = row_count.clone() + v(1);
        }
    }
    if !(row_count.is_truthy()) {
        let empty = builtin("document").invoke("createElement", &[v("div")]);
        empty.put("className", v("streamer-account-empty muted"));
        empty.put("textContent", t(v("noStreamerAccounts")));
        control("streamerAccountRows").invoke("append", std::slice::from_ref(&empty));
    }
    NONE
}

pub(super) fn streamer_accounts_from_form() -> Value {
    let selected_account_id = v(web::text(
        read!(active_streamer_settings_account_id).or_value(|| v("")),
    ))
    .invoke("trim", &[]);
    let current_mmr = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v(control("streamerMmr").prop("value").unchecked_into_f64()).or_value(|| v(0))],
            ),
        ],
    );
    let current_goal_mmr = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v(control("streamerGoalMmr")
                    .prop("value")
                    .unchecked_into_f64())
                .or_value(|| v(0))],
            ),
        ],
    );
    let current_goal_start_mmr = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v(control("streamerGoalStartMmr")
                    .prop("value")
                    .unchecked_into_f64())
                .or_value(|| v(0))],
            ),
        ],
    );
    {
        let mut entries = Vec::new();
        entries.extend(web::items(
            &control("streamerAccountRows")
                .invoke("querySelectorAll", &[v(".streamer-account-row")]),
        ));
        list(&entries)
    }
    .map_items(|row, _| {
        let row_account_id = v(web::text(row.prop("dataset").prop("accountId")));
        let row_mmr = if row_account_id == selected_account_id {
            current_mmr.clone()
        } else {
            v(row
                .prop("dataset")
                .prop("mmr")
                .or_value(|| v(0))
                .unchecked_into_f64())
        };
        let row_goal_mmr = if row_account_id == selected_account_id {
            current_goal_mmr.clone()
        } else {
            v(row
                .prop("dataset")
                .prop("goalMmr")
                .or_value(|| v(0))
                .unchecked_into_f64())
        };
        let row_goal_start_mmr = if row_account_id == selected_account_id {
            current_goal_start_mmr.clone()
        } else {
            v(row
                .prop("dataset")
                .prop("goalStartMmr")
                .or_value(|| v(0))
                .unchecked_into_f64())
        };
        record([
            (
                "accountId",
                v(row.prop("dataset").prop("accountId").unchecked_into_f64()),
            ),
            (
                "label",
                row.prop("dataset").prop("label").or_value(|| v("")),
            ),
            ("mmr", row_mmr.clone()),
            ("goalMmr", row_goal_mmr.clone()),
            (
                "goalStartMmr",
                (if (row_goal_mmr).gt(&v(0)) {
                    row_goal_start_mmr.clone()
                } else {
                    v(0)
                }),
            ),
        ])
    })
    .filter_items(|account, _| {
        builtin("Number")
            .invoke("isFinite", &[account.prop("accountId")])
            .and_value(|| v((account.prop("accountId")).gt(&v(0))))
    })
}

pub(super) fn add_streamer_account() -> Value {
    let account_id = normalize_dota_account_id_input(control("streamerAccountId").prop("value"));
    let label = control("streamerAccountLabel")
        .prop("value")
        .invoke("trim", &[]);
    let existing_accounts = streamer_accounts_from_form();
    let fallback_mmr = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v(control("streamerMmr").prop("value").unchecked_into_f64()).or_value(|| v(0))],
            ),
        ],
    );
    let fallback_goal_mmr = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v(control("streamerGoalMmr")
                    .prop("value")
                    .unchecked_into_f64())
                .or_value(|| v(0))],
            ),
        ],
    );
    let fallback_goal_start_mmr = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v(control("streamerGoalStartMmr")
                    .prop("value")
                    .unchecked_into_f64())
                .or_value(|| v(0))],
            ),
        ],
    );
    let editor_mmr = builtin("Math").invoke(
        "max",
        &[
            v(0),
            builtin("Math").invoke(
                "trunc",
                &[v(control("streamerAccountMmr")
                    .prop("value")
                    .unchecked_into_f64())
                .or_value(|| v(0))],
            ),
        ],
    );
    let mmr = if (!((read!(editing_streamer_account_id)).is_truthy())
        && (existing_accounts.prop("length") == v(0)))
        && (editor_mmr).le(&v(0))
    {
        fallback_mmr.clone()
    } else {
        editor_mmr.clone()
    };
    if !(account_id.is_truthy()) {
        builtin("alert").call(&[t(v("streamerAccountId"))]);
        return NONE;
    }
    let previous_account_id = read!(editing_streamer_account_id).or_value(|| account_id.clone());
    let previous_row = if previous_account_id.is_truthy() {
        control("streamerAccountRows").invoke(
            "querySelector",
            &[v(format!(
                ".streamer-account-row[data-account-id=\"{}\"]",
                web::text(
                    builtin("CSS").invoke("escape", std::slice::from_ref(&previous_account_id))
                )
            ))],
        )
    } else {
        NULL
    };
    let previous_goal_mmr = if previous_row.is_truthy() {
        v(previous_row
            .prop("dataset")
            .prop("goalMmr")
            .or_value(|| v(0))
            .unchecked_into_f64())
    } else {
        if !((read!(editing_streamer_account_id)).is_truthy())
            && (existing_accounts.prop("length") == v(0))
        {
            fallback_goal_mmr.clone()
        } else {
            v(0)
        }
    };
    let goal_mmr = if v(web::text(previous_account_id.clone()))
        == v(web::text(read!(active_streamer_settings_account_id)))
    {
        builtin("Math").invoke(
            "max",
            &[
                v(0),
                builtin("Math").invoke(
                    "trunc",
                    &[v(control("streamerGoalMmr")
                        .prop("value")
                        .unchecked_into_f64())
                    .or_value(|| v(0))],
                ),
            ],
        )
    } else {
        previous_goal_mmr.clone()
    };
    let previous_goal_start_mmr = if previous_row.is_truthy() {
        v(previous_row
            .prop("dataset")
            .prop("goalStartMmr")
            .or_value(|| v(0))
            .unchecked_into_f64())
    } else {
        if !((read!(editing_streamer_account_id)).is_truthy())
            && (existing_accounts.prop("length") == v(0))
        {
            fallback_goal_start_mmr.clone()
        } else {
            v(0)
        }
    };
    let goal_start_mmr = if (goal_mmr).gt(&v(0))
        && (v(web::text(previous_account_id.clone()))
            == v(web::text(read!(active_streamer_settings_account_id))))
    {
        builtin("Math").invoke(
            "max",
            &[
                v(0),
                builtin("Math").invoke(
                    "trunc",
                    &[v(control("streamerGoalStartMmr")
                        .prop("value")
                        .unchecked_into_f64())
                    .or_value(|| v(0))],
                ),
            ],
        )
    } else {
        if (goal_mmr).gt(&v(0)) {
            previous_goal_start_mmr.clone()
        } else {
            v(0)
        }
    };
    let accounts = existing_accounts.filter_items(|account, _| {
        v(v(web::text(account.prop("accountId"))) != previous_account_id)
            .and_value(|| v(v(web::text(account.prop("accountId"))) != account_id))
    });
    accounts.invoke(
        "push",
        &[record([
            ("accountId", v(account_id.unchecked_into_f64())),
            ("label", label.clone()),
            ("mmr", mmr.clone()),
            ("goalMmr", goal_mmr.clone()),
            ("goalStartMmr", goal_start_mmr.clone()),
        ])],
    );
    mark_streamer_settings_account_interaction(account_id.clone());
    render_streamer_settings_account_options(
        accounts.clone(),
        read!(snapshot)
            .prop("state")
            .prop("streamerStats")
            .or_value(object),
        read!(active_streamer_settings_account_id),
    );
    control("streamerMmr").put("value", v(web::text(mmr.clone())));
    control("streamerGoalMmr").put("value", v(web::text(goal_mmr.clone())));
    control("streamerGoalStartMmr").put("value", v(web::text(goal_start_mmr.clone())));
    render_streamer_accounts(
        accounts.clone(),
        read!(snapshot)
            .prop("state")
            .prop("streamerStats")
            .or_value(object),
        read!(active_streamer_settings_account_id),
    );
    render_streamer_stats_preview(
        read!(snapshot)
            .prop("state")
            .prop("streamerStats")
            .or_value(object),
        object()
            .extend_props(
                read!(snapshot)
                    .prop("config")
                    .prop("protection")
                    .prop("matchIntel")
                    .or_value(object),
            )
            .with("streamerAccounts", accounts.clone()),
        read!(active_streamer_settings_account_id),
    );
    render_streamer_goal_preview(
        read!(snapshot)
            .prop("state")
            .prop("streamerStats")
            .or_value(object),
        object()
            .extend_props(
                read!(snapshot)
                    .prop("config")
                    .prop("protection")
                    .prop("matchIntel")
                    .or_value(object),
            )
            .with("streamerAccounts", accounts.clone()),
        read!(active_streamer_settings_account_id),
    );
    reset_streamer_account_editor();
    save_protection(record([("matchIntel", protection_match_intel_from_form())])).alert_on_error();
    NONE
}

pub(super) fn edit_streamer_account(row: Value) -> Value {
    if !(row.is_truthy()) {
        return NONE;
    }
    write!(
        editing_streamer_account_id,
        row.prop("dataset").prop("accountId").or_value(|| v(""))
    );
    mark_streamer_settings_account_interaction(read!(editing_streamer_account_id));
    control("streamerAccountId").put("value", read!(editing_streamer_account_id));
    control("streamerAccountLabel").put(
        "value",
        row.prop("dataset").prop("label").or_value(|| v("")),
    );
    control("streamerAccountMmr").put("value", row.prop("dataset").prop("mmr").or_value(|| v("0")));
    let match_intel = read!(snapshot)
        .prop("config")
        .prop("protection")
        .prop("matchIntel")
        .or_value(object);
    let stats = read!(snapshot)
        .prop("state")
        .prop("streamerStats")
        .or_value(object);
    render_streamer_settings_account_options(
        match_intel.prop("streamerAccounts").or_value(|| list(&[])),
        stats.clone(),
        read!(active_streamer_settings_account_id),
    );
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
    update_streamer_account_editor_mode();
    control("streamerAccountId").invoke("focus", &[]);
    NONE
}

pub(super) fn reset_streamer_account_editor() -> Value {
    write!(editing_streamer_account_id, v(""));
    control("streamerAccountId").put("value", v(""));
    control("streamerAccountLabel").put("value", v(""));
    control("streamerAccountMmr").put("value", v(""));
    update_streamer_account_editor_mode();
    NONE
}

pub(super) fn update_streamer_account_editor_mode() -> Value {
    let editing = v((read!(editing_streamer_account_id)).is_truthy());
    control("addStreamerAccount").put(
        "textContent",
        if editing.is_truthy() {
            t(v("saveStreamerAccount"))
        } else {
            t(v("addStreamerAccount"))
        },
    );
    control("cancelStreamerAccountEdit").put("hidden", v(!(editing.is_truthy())));
    NONE
}

pub(super) fn add_custom_notable_player() -> Value {
    let account_id = normalize_dota_account_id_input(control("notablePlayerId").prop("value"));
    let name = control("notablePlayerName")
        .prop("value")
        .invoke("trim", &[]);
    let country_code = normalize_country_code(control("notablePlayerCountry").prop("value"));
    if !(account_id.is_truthy()) {
        builtin("alert").call(&[t(v("notablePlayerId"))]);
        return NONE;
    }
    if !(name.is_truthy()) {
        builtin("alert").call(&[t(v("notablePlayerName"))]);
        return NONE;
    }
    if (control("notablePlayerCountry")
        .prop("value")
        .invoke("trim", &[]))
    .is_truthy()
        && !(country_code.is_truthy())
    {
        builtin("alert").call(&[t(v("notablePlayerCountry"))]);
        return NONE;
    }
    let previous_account_id =
        read!(editing_notable_player_account_id).or_value(|| account_id.clone());
    let players = custom_notable_players_from_form().filter_items(|player, _| {
        v(v(web::text(player.prop("accountId"))) != previous_account_id)
            .and_value(|| v(v(web::text(player.prop("accountId"))) != account_id))
    });
    players.invoke(
        "push",
        &[record([
            ("accountId", v(account_id.unchecked_into_f64())),
            ("name", name.clone()),
            ("countryCode", country_code.clone()),
        ])],
    );
    render_custom_notable_players(players.clone());
    reset_notable_player_editor();
    save_protection(record([("matchIntel", protection_match_intel_from_form())])).alert_on_error();
    NONE
}

pub(super) fn edit_custom_notable_player(row: Value) -> Value {
    if !(row.is_truthy()) {
        return NONE;
    }
    write!(
        editing_notable_player_account_id,
        row.prop("dataset").prop("accountId").or_value(|| v(""))
    );
    control("notablePlayerId").put("value", read!(editing_notable_player_account_id));
    control("notablePlayerName").put("value", row.prop("dataset").prop("name").or_value(|| v("")));
    control("notablePlayerCountry").put(
        "value",
        normalize_country_code(row.prop("dataset").prop("countryCode")),
    );
    update_notable_player_editor_mode();
    control("notablePlayerId").invoke("focus", &[]);
    NONE
}

pub(super) fn reset_notable_player_editor() -> Value {
    write!(editing_notable_player_account_id, v(""));
    control("notablePlayerId").put("value", v(""));
    control("notablePlayerName").put("value", v(""));
    control("notablePlayerCountry").put("value", v(""));
    update_notable_player_editor_mode();
    NONE
}

pub(super) fn update_notable_player_editor_mode() -> Value {
    let editing = v((read!(editing_notable_player_account_id)).is_truthy());
    control("addNotablePlayer").put(
        "textContent",
        if editing.is_truthy() {
            t(v("saveNotablePlayer"))
        } else {
            t(v("addNotablePlayer"))
        },
    );
    control("cancelNotablePlayerEdit").put("hidden", v(!(editing.is_truthy())));
    NONE
}

pub(super) fn normalize_dota_account_id_input(value: Value) -> Value {
    bindings::account_id(v(web::text(value.clone().or_value(|| v("")))))
}

pub(super) fn normalize_country_code(value: Value) -> Value {
    bindings::country_code(v(web::text(value.clone().or_value(|| v("")))))
}
