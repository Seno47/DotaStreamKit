//! Infers All Pick phase boundaries from team rosters and heterogeneous Dota draft packets.
use crate::json::{contains_one, display, entries, first, number, text, truthy};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Team {
    Radiant,
    Dire,
}

impl Team {
    fn other(self) -> Self {
        match self {
            Self::Radiant => Self::Dire,
            Self::Dire => Self::Radiant,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Radiant => "radiant",
            Self::Dire => "dire",
        }
    }
    fn index(self) -> usize {
        self as usize
    }
}

fn team(v: Option<&Value>) -> Option<Team> {
    let v = v?;
    let raw = display(v).to_ascii_lowercase();
    if contains_one(&raw, &["radiant", "good", "team2"]) || raw == "2" {
        return Some(Team::Radiant);
    }
    if contains_one(&raw, &["dire", "bad", "team3"]) || raw == "3" {
        return Some(Team::Dire);
    }
    let n = if v.is_null() { 0.0 } else { number(v)? };
    if n >= 128.0 {
        Some(Team::Dire)
    } else if n >= 0.0 {
        Some(Team::Radiant)
    } else {
        None
    }
}

fn picked(v: &Value) -> bool {
    if v.is_null() {
        return false;
    }
    if let Some(n) = number(v) {
        return n > 0.0;
    }
    !matches!(
        display(v).trim().to_ascii_lowercase().as_str(),
        "" | "0" | "-1" | "none" | "null" | "undefined" | "npc_dota_hero_"
    )
}

fn token(v: &Value) -> String {
    if let Some(n) = number(v).filter(|n| *n > 0.0) {
        format!("id:{}", n.trunc())
    } else {
        format!("name:{}", display(v).trim().to_ascii_lowercase())
    }
}

type Picks = [HashSet<String>; 2];
const HERO_KEYS: &[&str] = &[
    "hero_id",
    "heroId",
    "hero",
    "hero_name",
    "heroName",
    "selected_hero",
    "selectedHero",
    "selected_hero_id",
    "selectedHeroId",
    "picked_hero",
    "pickedHero",
];

fn visit_draft(v: &Value, path: &str, picks: &mut Picks) {
    let inherited = team(Some(&Value::String(path.into())));
    if let Some(items) = v.as_array() {
        for (index, child) in items.iter().enumerate() {
            if let Some(side) = inherited.filter(|_| picked(child)) {
                picks[side.index()].insert(token(child));
            } else if child.is_object() || child.is_array() {
                visit_draft(child, &format!("{path}_{index}"), picks);
            }
        }
    } else if let Some(map) = v.as_object() {
        let side = team(first(
            v,
            &["team", "team_name", "teamName", "pick_team", "pickTeam"],
        ))
        .or(inherited);
        if let (Some(side), Some(hero)) = (
            side,
            HERO_KEYS
                .iter()
                .filter_map(|k| map.get(*k))
                .find(|h| picked(h)),
        ) {
            picks[side.index()].insert(token(hero));
        }
        for (key, child) in map {
            let key = key.to_ascii_lowercase();
            let path = if path.is_empty() {
                key.clone()
            } else {
                format!("{path}_{key}")
            };
            if child.is_object() || child.is_array() {
                visit_draft(child, &path, picks);
            } else if picked(child)
                && contains_one(&key, &["hero", "pick", "selected"])
                && let Some(side) = team(Some(&Value::String(path)))
            {
                picks[side.index()].insert(token(child));
            }
        }
    }
}

fn roster_picks(roster: &Value) -> Picks {
    let mut picks = Picks::default();
    for (key, p) in entries(roster) {
        if key == "player0"
            || !first(p, &["hero_id", "heroId", "hero_name", "heroName", "hero"])
                .is_some_and(picked)
        {
            continue;
        }
        let side = team(first(p, &["team_name", "team"])).or_else(|| {
            number(first(p, &["player_slot", "playerSlot"])?).map(|s| {
                if s >= 128.0 {
                    Team::Dire
                } else {
                    Team::Radiant
                }
            })
        });
        let Some(side) = side else {
            continue;
        };
        let id = if let Some(a) = first(
            p,
            &[
                "accountid",
                "account_id",
                "accountId",
                "steamid",
                "steam_id",
            ],
        )
        .filter(|v| truthy(v))
        {
            format!("account:{}", display(a))
        } else if let Some(s) = first(p, &["player_slot", "playerSlot", "team_slot", "teamSlot"]) {
            format!("slot:{}", display(s))
        } else {
            format!("key:{key}")
        };
        picks[side.index()].insert(id);
    }
    picks
}

/// Counts distinct confirmed picks for each team, capped at five.
pub fn counts(payload: &Value, player_team: &Value, player_picked: bool) -> Value {
    let roster = if truthy(&payload["allplayers"]) {
        &payload["allplayers"]
    } else {
        &payload["players"]
    };
    let roster_present = roster.is_array() || roster.is_object();
    let roster = roster_picks(roster);
    let mut draft = Picks::default();
    visit_draft(&payload["draft"], "", &mut draft);
    let draft_present = draft.iter().any(|p| !p.is_empty());
    let source = match (roster_present, draft_present) {
        (true, true) => "roster+draft",
        (true, false) => "roster",
        (false, true) => "draft",
        (false, false) => "none",
    };
    let own = team(Some(player_team));
    let count = |side: Team| {
        let index = side.index();
        roster[index]
            .len()
            .max(draft[index].len())
            .min(5)
            .max(usize::from(own == Some(side) && player_picked))
    };
    json!({"radiant":count(Team::Radiant),"dire":count(Team::Dire),"source":source,"reliable":roster_present || draft_present})
}

fn active_team(draft: &Value) -> Option<Team> {
    let explicit = first(
        draft,
        &[
            "active_team",
            "activeteam",
            "activeTeam",
            "pick_team",
            "pickTeam",
        ],
    );
    team(explicit).or_else(|| {
        entries(draft).find_map(|(k, v)| {
            let k = k.to_ascii_lowercase();
            let team_key = (k.contains("active") && k.contains("team"))
                || k.split_once("pick")
                    .is_some_and(|(_, tail)| tail.contains("team"));
            team_key.then(|| team(Some(v))).flatten()
        })
    })
}

/// Resolves the player's 2/4/5 pick phase, retaining its target through successive packets.
pub fn phase(input: &Value) -> Value {
    phase_parts(
        &input["previous"],
        &input["payload"],
        &input["gameState"],
        truthy(&input["playerHeroPicked"]),
        &input["playerTeam"],
        truthy(&input["lifecycle"]["newDraft"]),
    )
}

pub(crate) fn phase_parts(
    previous: &Value,
    payload: &Value,
    state: &Value,
    is_picked: bool,
    player_team: &Value,
    fresh: bool,
) -> Value {
    let own = team(Some(player_team));
    let counts = counts(
        payload,
        &own.map(|t| json!(t.key())).unwrap_or(Value::Null),
        is_picked,
    );
    let own_count = own.and_then(|t| counts[t.key()].as_u64());
    let enemy_count = own.and_then(|t| counts[t.other().key()].as_u64());
    let state = text(state).to_ascii_uppercase();
    let mut target = number(&previous["ownPickPhaseTargetCount"])
        .filter(|n| [2.0, 4.0, 5.0].contains(n))
        .map(|n| n as u64);
    let ended = if !state.contains("HERO_SELECTION") {
        let ended = is_picked
            && !fresh
            && contains_one(
                &state,
                &[
                    "STRATEGY_TIME",
                    "TEAM_SHOWCASE",
                    "PRE_GAME",
                    "GAME_IN_PROGRESS",
                ],
            );
        if !ended {
            target = None;
        }
        ended
    } else if !is_picked || own.is_none() {
        target = None;
        false
    } else {
        if fresh {
            target = None;
        }
        let required = *target.get_or_insert(match own_count.unwrap_or_default() {
            0..=2 => 2,
            3..=4 => 4,
            _ => 5,
        });
        let active = active_team(&payload["draft"]);
        (!fresh && previous["ownPickPhaseEnded"] == true)
            || (counts["reliable"] == true
                && own_count >= Some(required)
                && enemy_count >= Some(required))
            || (active.is_some() && active != own)
    };
    json!({"ownPickPhaseEnded":ended,"ownTeamPickedHeroCount":own_count,"enemyTeamPickedHeroCount":enemy_count,
        "ownPickPhaseTargetCount":target,"ownPickPhaseSource":counts["source"]})
}
