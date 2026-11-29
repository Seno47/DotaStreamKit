//! Accounts in the local dashboard.
use super::*;
pub(super) fn render_events(events: Value) -> Value {
    control("events").put("innerHTML", v(""));
    for event in web::items(&events.invoke("slice", &[v(0), v(20)])) {
        {
            let row = builtin("document").invoke("createElement", &[v("div")]);
            row.put("className", v("event"));
            row.put(
                "textContent",
                v(format!(
                    "{} [{}] {}",
                    web::text(
                        construct("Date", &[event.prop("at")]).invoke("toLocaleTimeString", &[])
                    ),
                    web::text(event.prop("type")),
                    web::text(event.prop("message"))
                )),
            );
            control("events").invoke("append", std::slice::from_ref(&row));
        }
    }
    NONE
}

pub(super) fn render_custom_notable_players(players: Value) -> Value {
    control("customNotablePlayersRows").put("innerHTML", v(""));
    let mut row_count = v(0);
    for player in web::items(
        &(if (builtin("Array").invoke("isArray", std::slice::from_ref(&players))).is_truthy() {
            players.clone()
        } else {
            list(&[])
        }),
    ) {
        {
            let account_id =
                v(web::text(player.prop("accountId").or_value(|| v("")))).invoke("trim", &[]);
            if !(account_id.is_truthy()) {
                continue;
            }
            let country_code = normalize_country_code(player.prop("countryCode"));
            let row = builtin("document").invoke("createElement", &[v("div")]);
            row.put("className", v("notable-player-row"));
            row.prop("dataset").put("accountId", account_id.clone());
            row.prop("dataset").put(
                "name",
                v(web::text(player.prop("name").or_value(|| v("")))).invoke("trim", &[]),
            );
            row.prop("dataset").put("countryCode", country_code.clone());
            let id = builtin("document").invoke("createElement", &[v("span")]);
            id.put("className", v("notable-player-id"));
            id.put("textContent", account_id.clone());
            let name = builtin("document").invoke("createElement", &[v("span")]);
            name.put("className", v("notable-player-name"));
            name.put(
                "textContent",
                row.prop("dataset").prop("name").or_value(|| v("-")),
            );
            let country = builtin("document").invoke("createElement", &[v("span")]);
            country.put("className", v("notable-player-country"));
            country.put(
                "textContent",
                if country_code.is_truthy() {
                    v(format!(
                        "{} {}",
                        web::text(country_flag_emoji(country_code.clone())),
                        web::text(country_code.clone())
                    ))
                } else {
                    v("-")
                },
            );
            let actions = builtin("document").invoke("createElement", &[v("div")]);
            actions.put("className", v("notable-player-actions"));
            let edit = builtin("document").invoke("createElement", &[v("button")]);
            edit.put("type", v("button"));
            edit.put("className", v("notable-player-edit"));
            edit.prop("dataset").put("action", v("edit-notable-player"));
            edit.put("textContent", t(v("editNotablePlayer")));
            let remove = builtin("document").invoke("createElement", &[v("button")]);
            remove.put("type", v("button"));
            remove.put("className", v("notable-player-remove"));
            remove
                .prop("dataset")
                .put("action", v("remove-notable-player"));
            remove.put("textContent", t(v("removeNotablePlayer")));
            actions.invoke("append", &[edit.clone(), remove.clone()]);
            row.invoke(
                "append",
                &[id.clone(), name.clone(), country.clone(), actions.clone()],
            );
            control("customNotablePlayersRows").invoke("append", std::slice::from_ref(&row));
            row_count = row_count.clone() + v(1);
        }
    }
    if !(row_count.is_truthy()) {
        let empty = builtin("document").invoke("createElement", &[v("div")]);
        empty.put("className", v("notable-player-empty muted"));
        empty.put("textContent", t(v("noCustomNotablePlayers")));
        control("customNotablePlayersRows").invoke("append", std::slice::from_ref(&empty));
    }
    NONE
}

pub(super) fn custom_notable_players_from_form() -> Value {
    {
        let mut entries = Vec::new();
        entries.extend(web::items(
            &control("customNotablePlayersRows")
                .invoke("querySelectorAll", &[v(".notable-player-row")]),
        ));
        list(&entries)
    }
    .map_items(|row, _| {
        record([
            (
                "accountId",
                v(row.prop("dataset").prop("accountId").unchecked_into_f64()),
            ),
            ("name", row.prop("dataset").prop("name").or_value(|| v(""))),
            (
                "countryCode",
                normalize_country_code(row.prop("dataset").prop("countryCode")),
            ),
        ])
    })
    .filter_items(|player, _| {
        builtin("Number")
            .invoke("isFinite", &[player.prop("accountId")])
            .and_value(|| v((player.prop("accountId")).gt(&v(0))))
    })
}

pub(super) fn sync_streamer_settings_account(accounts: Value, stats: Value) -> Value {
    let normalized_accounts =
        if (builtin("Array").invoke("isArray", std::slice::from_ref(&accounts))).is_truthy() {
            accounts.clone()
        } else {
            list(&[])
        };
    let current_account_id = v(web::text(
        stats
            .prop("streamerAccountId")
            .or_value(|| stats.prop("lastStreamerAccountId"))
            .or_value(|| v("")),
    ))
    .invoke("trim", &[]);
    let known_ids = construct(
        "Set",
        &[normalized_accounts
            .map_items(|account, _| v(web::text(account.prop("accountId").or_value(|| v("")))))
            .invoke("filter", &[builtin("Boolean")])],
    );
    let now = builtin("Date").invoke("now", &[]);
    let locked_by_user = v((read!(active_streamer_settings_account_touched_at)).gt(&v(0)))
        .and_value(|| {
            v(
                (now.clone() - read!(active_streamer_settings_account_touched_at))
                    .lt(&read!(streamer_settings_account_lock_ms)),
            )
        });
    let mut selected = v(web::text(
        read!(active_streamer_settings_account_id).or_value(|| v("")),
    ))
    .invoke("trim", &[]);
    if (selected.is_truthy() && !((known_ids.invoke("has", &[selected.clone()])).is_truthy()))
        && (selected != current_account_id)
    {
        selected = v("");
    }
    if current_account_id.is_truthy()
        && ((!(selected.is_truthy()) || !(locked_by_user.is_truthy()))
            || (selected == current_account_id))
    {
        selected = current_account_id.clone();
    }
    if !(selected.is_truthy()) {
        selected = normalized_accounts
            .prop(v(0))
            .prop("accountId")
            .or_value(|| v(""));
    }
    selected = v(web::text(selected.clone().or_value(|| v("")))).invoke("trim", &[]);
    write!(active_streamer_settings_account_id, selected.clone());
    builtin("localStorage").invoke(
        "setItem",
        &[v("dsk.streamerSettingsAccount"), selected.clone()],
    );
    render_streamer_settings_account_options(
        normalized_accounts.clone(),
        stats.clone(),
        selected.clone(),
    );
    selected.clone()
}

pub(super) fn mark_streamer_settings_account_interaction(account_id: Value) -> Value {
    let account_id = account_id.default_arg(|| read!(active_streamer_settings_account_id));
    write!(
        active_streamer_settings_account_id,
        v(web::text(account_id.clone().or_value(|| v("")))).invoke("trim", &[])
    );
    write!(
        active_streamer_settings_account_touched_at,
        builtin("Date").invoke("now", &[])
    );
    builtin("localStorage").invoke(
        "setItem",
        &[
            v("dsk.streamerSettingsAccount"),
            read!(active_streamer_settings_account_id),
        ],
    );
    builtin("localStorage").invoke(
        "setItem",
        &[
            v("dsk.streamerSettingsAccountTouchedAt"),
            v(web::text(read!(
                active_streamer_settings_account_touched_at
            ))),
        ],
    );
    NONE
}

pub(super) fn render_streamer_settings_account_options(
    accounts: Value,
    stats: Value,
    selected_account_id: Value,
) -> Value {
    if !((control("streamerSettingsAccount")).is_truthy()) {
        return NONE;
    }
    let current_account_id = v(web::text(
        stats
            .prop("streamerAccountId")
            .or_value(|| stats.prop("lastStreamerAccountId"))
            .or_value(|| v("")),
    ))
    .invoke("trim", &[]);
    let previous_value = control("streamerSettingsAccount").prop("value");
    control("streamerSettingsAccount").put("innerHTML", v(""));
    let seen = construct("Set", &[]);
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
            if !(account_id.is_truthy())
                || (seen.invoke("has", std::slice::from_ref(&account_id))).is_truthy()
            {
                continue;
            }
            seen.invoke("add", std::slice::from_ref(&account_id));
            let option = builtin("document").invoke("createElement", &[v("option")]);
            option.put("value", account_id.clone());
            let label = v(web::text(account.prop("label").or_value(|| v("")))).invoke("trim", &[]);
            option.put(
                "textContent",
                v(format!(
                    "{} ({}){}",
                    web::text(label.clone().or_value(|| account_id.clone())),
                    web::text(account_id.clone()),
                    web::text(if account_id == current_account_id {
                        v(format!(
                            " / {}",
                            web::text(t(v("streamerSettingsCurrentSuffix")))
                        ))
                    } else {
                        v("")
                    })
                )),
            );
            control("streamerSettingsAccount").invoke("append", std::slice::from_ref(&option));
        }
    }
    if current_account_id.is_truthy()
        && !((seen.invoke("has", std::slice::from_ref(&current_account_id))).is_truthy())
    {
        let option = builtin("document").invoke("createElement", &[v("option")]);
        option.put("value", current_account_id.clone());
        option.put(
            "textContent",
            v(format!(
                "{} / {}",
                web::text(current_account_id.clone()),
                web::text(t(v("streamerSettingsCurrentSuffix")))
            )),
        );
        control("streamerSettingsAccount").invoke("append", std::slice::from_ref(&option));
        seen.invoke("add", std::slice::from_ref(&current_account_id));
    }
    if !((control("streamerSettingsAccount")
        .prop("options")
        .prop("length"))
    .is_truthy())
    {
        let option = builtin("document").invoke("createElement", &[v("option")]);
        option.put("value", v(""));
        option.put("textContent", t(v("streamerSettingsFallback")));
        control("streamerSettingsAccount").invoke("append", std::slice::from_ref(&option));
    }
    control("streamerSettingsAccount").put(
        "value",
        if (seen.invoke("has", std::slice::from_ref(&selected_account_id))).is_truthy() {
            selected_account_id.clone()
        } else {
            v("")
        },
    );
    if previous_value != control("streamerSettingsAccount").prop("value") {
        write!(
            active_streamer_settings_account_id,
            control("streamerSettingsAccount").prop("value")
        );
    }
    NONE
}

pub(super) fn streamer_mmr_for_settings_account(settings: Value, account_id: Value) -> Value {
    let account = if (builtin("Array").invoke("isArray", &[settings.prop("streamerAccounts")]))
        .is_truthy()
        && account_id.is_truthy()
    {
        settings.prop("streamerAccounts").find_item(|item, _| {
            v(v(web::text(item.prop("accountId").or_value(|| v(""))))
                == v(web::text(account_id.clone())))
        })
    } else {
        NULL
    };
    let value = if account.is_truthy() {
        account.prop("mmr")
    } else {
        settings.prop("streamerMmr")
    };
    let number = v(value.clone().or_value(|| v(0)).unchecked_into_f64());
    if (builtin("Number").invoke("isFinite", std::slice::from_ref(&number))).is_truthy()
        && (number).gt(&v(0))
    {
        builtin("Math").invoke("trunc", std::slice::from_ref(&number))
    } else {
        v(0)
    }
}

pub(super) fn streamer_goal_mmr_for_settings_account(settings: Value, account_id: Value) -> Value {
    let account = if (builtin("Array").invoke("isArray", &[settings.prop("streamerAccounts")]))
        .is_truthy()
        && account_id.is_truthy()
    {
        settings.prop("streamerAccounts").find_item(|item, _| {
            v(v(web::text(item.prop("accountId").or_value(|| v(""))))
                == v(web::text(account_id.clone())))
        })
    } else {
        NULL
    };
    let number = v((if account.is_truthy() {
        account.prop("goalMmr")
    } else {
        settings.prop("streamerGoalMmr").or_value(|| v(0))
    })
    .unchecked_into_f64());
    if (builtin("Number").invoke("isFinite", std::slice::from_ref(&number))).is_truthy()
        && (number).gt(&v(0))
    {
        builtin("Math").invoke("trunc", std::slice::from_ref(&number))
    } else {
        v(0)
    }
}

pub(super) fn streamer_goal_start_mmr_for_settings_account(
    settings: Value,
    account_id: Value,
) -> Value {
    let account = if (builtin("Array").invoke("isArray", &[settings.prop("streamerAccounts")]))
        .is_truthy()
        && account_id.is_truthy()
    {
        settings.prop("streamerAccounts").find_item(|item, _| {
            v(v(web::text(item.prop("accountId").or_value(|| v(""))))
                == v(web::text(account_id.clone())))
        })
    } else {
        NULL
    };
    let number = v((if account.is_truthy() {
        account.prop("goalStartMmr")
    } else {
        settings.prop("streamerGoalStartMmr").or_value(|| v(0))
    })
    .unchecked_into_f64());
    if (builtin("Number").invoke("isFinite", std::slice::from_ref(&number))).is_truthy()
        && (number).gt(&v(0))
    {
        builtin("Math").invoke("trunc", std::slice::from_ref(&number))
    } else {
        v(0)
    }
}

pub(super) fn streamer_account_for_settings_account(settings: Value, account_id: Value) -> Value {
    if (builtin("Array").invoke("isArray", &[settings.prop("streamerAccounts")])).is_truthy()
        && account_id.is_truthy()
    {
        settings.prop("streamerAccounts").find_item(|item, _| {
            v(v(web::text(item.prop("accountId").or_value(|| v(""))))
                == v(web::text(account_id.clone())))
        })
    } else {
        NULL
    }
}
