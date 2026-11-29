//! Templates in the local dashboard.
use super::*;
pub(super) fn fill_template(template: Value, type_config: Value) -> Value {
    let gsi = read!(snapshot).prop("state").prop("gsi").or_value(object);
    let players = read!(snapshot)
        .prop("state")
        .prop("matchIntel")
        .prop("players")
        .or_value(|| list(&[]));
    let radiant_players = players
        .filter_items(|player, _| v(player.prop("team") == v("radiant")))
        .invoke(
            "sort",
            &[{
                callback2(move |left, right| {
                    v(left.prop("slot").unchecked_into_f64())
                        - v(right.prop("slot").unchecked_into_f64())
                })
            }],
        );
    let dire_players = players
        .filter_items(|player, _| v(player.prop("team") == v("dire")))
        .invoke(
            "sort",
            &[{
                callback2(move |left, right| {
                    v(left.prop("slot").unchecked_into_f64())
                        - v(right.prop("slot").unchecked_into_f64())
                })
            }],
        );
    let target = midpoint(type_config.prop("min"), type_config.prop("max")).or_value(|| v(8));
    let minute =
        midpoint(type_config.prop("minMinute"), type_config.prop("maxMinute")).or_value(|| v(10));
    let values = record([
        ("hero", gsi.prop("heroName").or_value(|| v("Pudge"))),
        (
            "match_id",
            gsi.prop("activeMatchId")
                .or_value(|| gsi.prop("matchId"))
                .or_value(|| v("1234567890")),
        ),
        (
            "radiant_team",
            gsi.prop("radiantTeamName").or_value(|| v("Radiant")),
        ),
        ("dire_team", gsi.prop("direTeamName").or_value(|| v("Dire"))),
        (
            "winning_team",
            (if gsi.prop("winTeam") == v("radiant") {
                gsi.prop("radiantTeamName").or_value(|| v("Radiant"))
            } else {
                if gsi.prop("winTeam") == v("dire") {
                    gsi.prop("direTeamName").or_value(|| v("Dire"))
                } else {
                    v("Radiant")
                }
            }),
        ),
        (
            "radiant_heroes",
            preview_hero_list(
                radiant_players.clone(),
                list(&[
                    v("Pudge"),
                    v("Crystal Maiden"),
                    v("Lina"),
                    v("Axe"),
                    v("Lion"),
                ]),
            ),
        ),
        (
            "dire_heroes",
            preview_hero_list(
                dire_players.clone(),
                list(&[
                    v("Juggernaut"),
                    v("Shadow Fiend"),
                    v("Warlock"),
                    v("Drow Ranger"),
                    v("Rubick"),
                ]),
            ),
        ),
        ("target", target.clone()),
        ("minute", minute.clone()),
        (
            "clock_minutes",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("clockTime")])).is_truthy() {
                builtin("Math").invoke(
                    "max",
                    &[
                        v(0),
                        builtin("Math").invoke("floor", &[(gsi.prop("clockTime") / v(60))]),
                    ],
                )
            } else {
                v(12)
            }),
        ),
        (
            "kills",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("kills")])).is_truthy() {
                gsi.prop("kills")
            } else {
                v(3)
            }),
        ),
        (
            "deaths",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("deaths")])).is_truthy() {
                gsi.prop("deaths")
            } else {
                v(1)
            }),
        ),
        (
            "assists",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("assists")])).is_truthy() {
                gsi.prop("assists")
            } else {
                v(7)
            }),
        ),
        (
            "last_hits",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("lastHits")])).is_truthy() {
                gsi.prop("lastHits")
            } else {
                v(68)
            }),
        ),
        (
            "denies",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("denies")])).is_truthy() {
                gsi.prop("denies")
            } else {
                v(6)
            }),
        ),
        (
            "level",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("level")])).is_truthy() {
                gsi.prop("level")
            } else {
                v(11)
            }),
        ),
        (
            "team_kills",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("teamKills")])).is_truthy() {
                gsi.prop("teamKills")
            } else {
                v(18)
            }),
        ),
        (
            "team_deaths",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("teamDeaths")])).is_truthy() {
                gsi.prop("teamDeaths")
            } else {
                v(11)
            }),
        ),
        (
            "team_assists",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("teamAssists")])).is_truthy() {
                gsi.prop("teamAssists")
            } else {
                v(24)
            }),
        ),
        (
            "enemy_kills",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("enemyKills")])).is_truthy() {
                gsi.prop("enemyKills")
            } else {
                v(14)
            }),
        ),
        (
            "enemy_deaths",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("enemyDeaths")])).is_truthy() {
                gsi.prop("enemyDeaths")
            } else {
                v(16)
            }),
        ),
        (
            "enemy_assists",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("enemyAssists")])).is_truthy() {
                gsi.prop("enemyAssists")
            } else {
                v(21)
            }),
        ),
        (
            "radiant_kills",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("radiantKills")])).is_truthy() {
                gsi.prop("radiantKills")
            } else {
                v(18)
            }),
        ),
        (
            "radiant_deaths",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("radiantDeaths")])).is_truthy() {
                gsi.prop("radiantDeaths")
            } else {
                v(14)
            }),
        ),
        (
            "radiant_assists",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("radiantAssists")])).is_truthy() {
                gsi.prop("radiantAssists")
            } else {
                v(31)
            }),
        ),
        (
            "dire_kills",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("direKills")])).is_truthy() {
                gsi.prop("direKills")
            } else {
                v(14)
            }),
        ),
        (
            "dire_deaths",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("direDeaths")])).is_truthy() {
                gsi.prop("direDeaths")
            } else {
                v(18)
            }),
        ),
        (
            "dire_assists",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("direAssists")])).is_truthy() {
                gsi.prop("direAssists")
            } else {
                v(25)
            }),
        ),
        (
            "total_kills",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("totalKills")])).is_truthy() {
                gsi.prop("totalKills")
            } else {
                v(32)
            }),
        ),
        (
            "total_deaths",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("totalDeaths")])).is_truthy() {
                gsi.prop("totalDeaths")
            } else {
                v(27)
            }),
        ),
        (
            "total_assists",
            (if (builtin("Number").invoke("isFinite", &[gsi.prop("totalAssists")])).is_truthy() {
                gsi.prop("totalAssists")
            } else {
                v(45)
            }),
        ),
    ]);
    add_preview_slot_values(
        values.clone(),
        v("radiant"),
        radiant_players.clone(),
        list(&[
            v("Pudge"),
            v("Crystal Maiden"),
            v("Lina"),
            v("Axe"),
            v("Lion"),
        ]),
    );
    add_preview_slot_values(
        values.clone(),
        v("dire"),
        dire_players.clone(),
        list(&[
            v("Juggernaut"),
            v("Shadow Fiend"),
            v("Warlock"),
            v("Drow Ranger"),
            v("Rubick"),
        ]),
    );
    builtin("Object")
        .invoke("entries", std::slice::from_ref(&values))
        .invoke(
            "reduce",
            &[
                {
                    callback2(move |text, entry_1| {
                        let key = entry_1.prop(0);
                        let value = entry_1.prop(1);
                        text.invoke(
                            "replaceAll",
                            &[v(format!("{{{}}}", web::text(key.clone()))), value.clone()],
                        )
                    })
                },
                template.clone(),
            ],
        )
}

pub(super) fn preview_hero_list(players: Value, fallback_heroes: Value) -> Value {
    let heroes = players
        .map_items(|player, _| readable_hero_name(player.prop("hero")))
        .invoke("filter", &[builtin("Boolean")]);
    (if (heroes.prop("length")).is_truthy() {
        heroes.clone()
    } else {
        fallback_heroes.clone()
    })
    .invoke("join", &[v(", ")])
}

pub(super) fn add_preview_slot_values(
    values: Value,
    team: Value,
    players: Value,
    fallback_heroes: Value,
) -> Value {
    for slot in 1..=5 {
        let index = v(slot);
        {
            let player = players.prop(index.clone() - v(1)).or_value(object);
            values.put(
                v(format!(
                    "{}_hero_{}",
                    web::text(team.clone()),
                    web::text(index.clone())
                )),
                readable_hero_name(player.prop("hero"))
                    .or_value(|| fallback_heroes.prop(index.clone() - v(1)))
                    .or_value(|| v("")),
            );
            values.put(
                v(format!(
                    "{}_player_{}",
                    web::text(team.clone()),
                    web::text(index.clone())
                )),
                player.prop("name").or_value(|| {
                    v(format!(
                        "{} {}",
                        web::text(if team == v("radiant") {
                            v("Radiant")
                        } else {
                            v("Dire")
                        }),
                        web::text(index.clone())
                    ))
                }),
            );
            values.put(
                v(format!(
                    "{}_account_{}",
                    web::text(team.clone()),
                    web::text(index.clone())
                )),
                player.prop("accountId").or_value(|| v("")),
            );
        }
    }
    NONE
}

pub(super) fn readable_hero_name(value: Value) -> Value {
    let raw = v(web::text(value.clone().or_value(|| v(""))))
        .invoke(
            "replace",
            &[v(js_sys::RegExp::new("^npc_dota_hero_", "")), v("")],
        )
        .invoke("replace", &[v(js_sys::RegExp::new("_", "g")), v(" ")])
        .invoke("trim", &[]);
    if raw.is_truthy() {
        raw.invoke(
            "replace",
            &[v(js_sys::RegExp::new("\\b\\w", "g")), {
                callback1(move |char| char.invoke("toUpperCase", &[]))
            }],
        )
    } else {
        v("")
    }
}

pub(super) fn midpoint(min: Value, max: Value) -> Value {
    if !((builtin("Number").invoke("isFinite", std::slice::from_ref(&min))).is_truthy())
        && !((builtin("Number").invoke("isFinite", std::slice::from_ref(&max))).is_truthy())
    {
        return v(0);
    }
    if !((builtin("Number").invoke("isFinite", std::slice::from_ref(&max))).is_truthy())
        || (max).le(&v(0))
    {
        return min.clone();
    }
    if !((builtin("Number").invoke("isFinite", std::slice::from_ref(&min))).is_truthy())
        || (min).le(&v(0))
    {
        return max.clone();
    }
    builtin("Math").invoke("round", &[((min.clone() + max.clone()) / v(2))])
}

pub(super) fn remember_template_input(input: Value) -> Value {
    if input.is_instance_of::<web_sys::HtmlInputElement>() && ((((((input.invoke("matches", &[v("#predictionTypes input[data-field=\"titleTemplate\"], #spectatorPredictionTypes input[data-field=\"titleTemplate\"]")])).is_truthy() || (input.invoke("matches", &[v("#predictionTypes input[data-field=\"yesTitle\"], #spectatorPredictionTypes input[data-field=\"yesTitle\"]")])).is_truthy()) || (input.invoke("matches", &[v("#predictionTypes input[data-field=\"noTitle\"], #spectatorPredictionTypes input[data-field=\"noTitle\"]")])).is_truthy()) || (input.invoke("matches", &[v("#customPredictionTitle, #spectatorCustomPredictionTitle")])).is_truthy()) || (input.invoke("matches", &[v("#customPredictionYes, #spectatorCustomPredictionYes")])).is_truthy()) || (input.invoke("matches", &[v("#customPredictionNo, #spectatorCustomPredictionNo")])).is_truthy()) {write!(last_template_input, input.clone());}
    NONE
}

pub(super) fn insert_variable(variable: Value) -> Value {
    let target = read!(last_template_input).or_value(|| builtin("document").invoke("querySelector", &[v("#predictionTypes input[data-field=\"titleTemplate\"], #spectatorPredictionTypes input[data-field=\"titleTemplate\"]")])).or_value(|| control("customPredictionTitle"));
    if !(target.is_truthy()) {
        return NONE;
    }
    target.invoke("focus", &[]);
    let start = target
        .prop("selectionStart")
        .coalesce(|| target.prop("value").prop("length"));
    let end = target
        .prop("selectionEnd")
        .coalesce(|| target.prop("value").prop("length"));
    target.invoke(
        "setRangeText",
        &[variable.clone(), start.clone(), end.clone(), v("end")],
    );
    target.invoke(
        "dispatchEvent",
        &[construct(
            "Event",
            &[v("input"), record([("bubbles", v(true))])],
        )],
    );
    NONE
}
