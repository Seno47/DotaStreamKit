//! Produces one public game snapshot from a Dota GSI packet and the previous snapshot.
use crate::roster::preferred;
use crate::{
    activity, draft, heroes,
    json::{contains_one, display, entries, first, metric, number, text, truthy},
    roster,
};
use regex_lite::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

static QUEUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(?i)queue|search|matchmaking|match_making|find.?match|finding.?match|game.?search|party.?search").expect("queue pattern")
});
static DEMO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)hero.?demo|demo.?hero").expect("demo pattern"));

fn queue_signal(v: &Value, depth: u8) -> bool {
    if depth > 3 || !truthy(v) {
        return false;
    }
    if v.is_object() || v.is_array() {
        entries(v).any(|(k, item)| QUEUE.is_match(&k) || queue_signal(item, depth + 1))
    } else {
        QUEUE.is_match(&display(v))
    }
}

fn hero_demo(packet: &Value) -> bool {
    ["map", "provider"].iter().any(|group| {
        let keys = if *group == "map" {
            &[
                "name",
                "map_name",
                "mapName",
                "customgamename",
                "custom_game_name",
                "customGameName",
                "game_mode",
                "gameMode",
            ][..]
        } else {
            &[
                "map",
                "map_name",
                "mapName",
                "customgamename",
                "custom_game_name",
                "customGameName",
            ]
        };
        keys.iter().any(|k| DEMO.is_match(text(&packet[group][k])))
    })
}

fn debug_fields(s: &Value, keys: &[&str]) -> Value {
    let mut out = json!({});
    if !s.is_object() && !s.is_array() {
        return out;
    }
    for k in keys {
        if let Some(v) = s.get(k).filter(|v| !v.is_null()) {
            out[k] = json!(display(v).chars().take(120).collect::<String>());
        }
    }
    out["keys"] = sorted_keys(s, 30);
    out
}

fn sorted_keys(s: &Value, n: usize) -> Value {
    let mut keys: Vec<_> = entries(s).map(|(k, _)| k).collect();
    keys.sort();
    keys.truncate(n);
    json!(keys)
}

fn active_draft_side(draft: &Value) -> Option<&'static str> {
    let normalize = |v: &Value| {
        let n = if v.is_null() { Some(0.0) } else { number(v) };
        if let Some(n) = n.filter(|n| *n >= 0.0) {
            return Some(if n < 128.0 { "radiant" } else { "dire" });
        }
        roster::side(v)
    };
    first(
        draft,
        &[
            "active_team",
            "activeteam",
            "activeTeam",
            "pick_team",
            "pickTeam",
        ],
    )
    .and_then(normalize)
    .or_else(|| {
        entries(draft).find_map(|(k, v)| {
            let k = k.to_ascii_lowercase();
            ((k.contains("team") && k.contains("active"))
                || k.split_once("pick")
                    .is_some_and(|(_, t)| t.contains("team")))
            .then(|| normalize(v))
            .flatten()
        })
    })
}

fn hero_name(hero: &Value, id: &Value, streamer: &Value, old: &Value) -> Value {
    let localized = text(preferred([&hero["localized_name"], &hero["localizedName"]])).trim();
    if !localized.is_empty() {
        return json!(localized);
    }
    if let Some(name) = heroes::lookup(id) {
        return json!(name);
    }
    let raw = preferred([&hero["name"], &streamer["hero"], &old["heroName"]]);
    if truthy(raw) {
        return json!(heroes::format(raw));
    }
    json!(heroes::lookup(&old["heroId"]))
}

/// Advances one match tick. The caller supplies the observation timestamp and the account's roster lookup.
pub fn snapshot(
    previous: &Value,
    packet: &Value,
    players: &Value,
    streamer: &Value,
    account: &Value,
    now: &str,
) -> Value {
    let map = &packet["map"];
    let p = &packet["player"];
    let prev = activity::previous_state(previous);
    let state_value = preferred([&map["game_state"]]);
    let state = text(state_value).to_ascii_uppercase();
    let id = [&map["matchid"], &map["match_id"]]
        .into_iter()
        .find(|v| truthy(v) && v.as_str() != Some("0"))
        .unwrap_or(&Value::Null);
    let clock = &map["clock_time"];
    let local = activity::local_payload(packet);
    let (candidates, signal) = activity::signal(packet);
    let activity = activity::inferred(&prev, &signal, &state, id, local, truthy(streamer));
    let playing = activity == "playing";
    let cycle = activity::cycle(&prev, &state, id, clock, &activity);
    let old_id = activity::match_id(previous);
    let inherit = playing
        && !cycle.changed
        && !cycle.fresh
        && !(truthy(id) && truthy(old_id) && !activity::same_id(id, old_id))
        && (local
            || (activity::in_game(&state)
                && text(&previous["playerActivity"]).eq_ignore_ascii_case("playing")));
    let old = if inherit { previous } else { &Value::Null };
    let (player, hero, own_roster) = if playing {
        (p, &packet["hero"], streamer)
    } else {
        (&Value::Null, &Value::Null, &Value::Null)
    };
    let team = if playing {
        activity::player_team(p, streamer, old)
    } else {
        None
    };
    let hero_id = first(hero, &["id", "hero_id"]).unwrap_or(&old["heroId"]);
    let hero_name = hero_name(hero, hero_id, own_roster, old);
    let has_hero = [
        &hero["name"],
        &hero["localized_name"],
        &hero["id"],
        &hero["hero_id"],
        &own_roster["hero"],
    ]
    .into_iter()
    .any(truthy);
    let picked = !state.contains("POST_GAME")
        && (has_hero
            || (inherit
                && [&old["playerHeroPicked"], &old["heroName"], &old["heroId"]]
                    .into_iter()
                    .any(truthy)));
    let phase = draft::phase_parts(old, packet, state_value, picked, &json!(team), cycle.fresh);
    let active = activity::active_match(&prev, id, &state, &activity, &cycle);
    let context_id = preferred([&active, id]);
    let context = if truthy(context_id) {
        format!("match:{}", display(context_id))
    } else if activity == "spectating" {
        format!("spectator:{}", cycle.spectator)
    } else {
        format!("draft:{}", cycle.draft)
    };
    let other_activity = truthy(&activity) && activity != "spectating" && !playing;
    let in_game = activity::in_game(&state)
        && !contains_one(&state, &["DISCONNECT", "POST_GAME"])
        && !other_activity;
    let left = truthy(&active)
        && !state.contains("POST_GAME")
        && (state.contains("DISCONNECT")
            || other_activity
            || !activity::in_game(&state)
            || (activity::live(&state) && playing && !local && !truthy(streamer)));
    let debug = json!({
        "inferred":activity,"source":signal["source"],"explicitValue":signal["value"],"explicitNormalized":signal["normalized"],"candidates":candidates,
        "fallback":{"localPlayerPayload":local,"streamerAccountId":account,"streamerInMatch":truthy(streamer),"streamerMatchHero":text(&streamer["hero"]),"streamerMatchTeam":streamer["team"],"matchPlayerCount":players.as_array().map_or(0,Vec::len)},
        "payloadKeys":sorted_keys(packet,50),
        "provider":debug_fields(&packet["provider"],&["name","appid","version","timestamp","activity","status","player_activity","playerActivity"]),
        "map":debug_fields(map,&["name","matchid","match_id","game_state","clock_time","activity","status","player_activity","playerActivity"]),
        "player":debug_fields(p,&["activity","status","state","team_name","team","accountid","account_id","steamid","player_slot","team_slot"])
    });
    let mut out = json!({"connected":true,"lastSeenAt":now,"gameState":state_value,"clockTime":clock.as_number(),"matchId":id,"activeMatchId":active,
        "playerActivity":activity,"playerActivitySource":signal["source"],"activityDebug":debug,"playerTeam":team,
        "radiantTeamName":roster::team_name(packet,players,"radiant"),"direTeamName":roster::team_name(packet,players,"dire"),
        "playerSlotRaw":first(player,&["player_slot","playerSlot"]),"playerTeamSlotRaw":first(player,&["team_slot","teamSlot"]),
        "winTeam":roster::side(&map["win_team"]),"heroName":hero_name,"heroId":hero_id,"playerHeroPicked":picked,"draftActiveTeam":active_draft_side(&packet["draft"]),
        "draftCycle":cycle.draft,"spectatorCycle":cycle.spectator,"matchContextKey":context,"queueSearchSignal":queue_signal(packet,0),
        "inGameScreen":in_game,"leftGameView":left,"heroDemoMode":hero_demo(packet)});
    let fallback_activity = if activity::in_game(&state) {
        &prev["playerActivity"]
    } else {
        &Value::Null
    };
    out["lifecycleSeed"] = json!({"gameState":preferred([state_value,&prev["gameState"]]),"playerActivity":preferred([&activity,fallback_activity]),
        "clockTime":if clock.is_number(){clock}else{&prev["clockTime"]},"matchId":id,"activeMatchId":active,"lastSeenAt":now});
    for (k, v) in [
        ("kills", &player["kills"]),
        ("deaths", &player["deaths"]),
        ("assists", &player["assists"]),
        ("denies", &player["denies"]),
        ("level", &hero["level"]),
        (
            "lastHits",
            first(player, &["last_hits", "lastHits"]).unwrap_or(&Value::Null),
        ),
    ] {
        out[k] = metric(v).map_or_else(|| old[k].clone(), |n| json!(n));
    }
    for fields in [phase, roster::team_stats(packet, team)] {
        if let (Some(dst), Value::Object(src)) = (out.as_object_mut(), fields) {
            dst.extend(src);
        }
    }
    out
}
