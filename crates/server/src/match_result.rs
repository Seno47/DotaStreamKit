//! Match-scoped evidence shared by Twitch settlement and the streamer's W/L and MMR.
use dota_game_core::automation;
use serde_json::{Value, json};

const MIN_GAME_SECONDS: i64 = 300;

fn post_game(g: &Value) -> bool {
    g["gameState"]
        .as_str()
        .is_some_and(|s| s.ends_with("POST_GAME"))
}

pub(crate) fn reported_unscored(map: &Value) -> bool {
    let outcome = &map["match_outcome"];
    // Dota's EMatchOutcome NotScored variants, when supplied by the feed.
    let code = outcome.as_i64().or_else(|| outcome.as_str()?.parse().ok());
    matches!(code, Some(5 | 64..=69))
        || outcome.as_str().is_some_and(|s| {
            s == "k_EMatchOutcome_NoTeamWinner" || s.starts_with("k_EMatchOutcome_NotScored_")
        })
}

pub fn observe(previous: &Value, g: &mut Value, packet: &Value, history: &Value) {
    let seed = &previous["lifecycleSeed"];
    let prior = &seed["matchEvidence"];
    let ended = post_game(g);
    // A final packet may omit the match ID and the local player block.
    let adjacent = seed["gameState"].as_str().is_some_and(|s| {
        [
            "GAME_IN_PROGRESS",
            "PRE_GAME",
            "STRATEGY_TIME",
            "HERO_SELECTION",
            "TEAM_SHOWCASE",
            "POST_GAME",
        ]
        .iter()
        .any(|phase| s.ends_with(phase))
    });
    if ended && automation::match_id(g).is_null() && adjacent && !prior["id"].is_null() {
        g["matchId"] = prior["id"].clone();
    }
    let id = automation::match_id(g);
    let context = automation::context(g, automation::profile(g));
    // A known match ID is shared across views. Without one, require the same draft/view cycle.
    let same = if id.is_null() {
        prior["id"].is_null() && prior["context"] == context
    } else {
        key(&id) == key(&prior["id"])
    };
    let old = if same { prior } else { &Value::Null };
    let live = g["gameState"]
        .as_str()
        .is_some_and(|s| s.ends_with("GAME_IN_PROGRESS"));
    let clock = (live || ended).then(|| g["clockTime"].as_i64()).flatten();
    let peak = old["peakClock"].as_i64().into_iter().chain(clock).max();
    let unscored = recorded(history, &id) == Some("unscored")
        || old["unscored"] == true
        || reported_unscored(&packet["map"])
        || (ended && packet["map"]["is_scored"] == false);
    let short = ended && peak.is_some_and(|n| n < MIN_GAME_SECONDS);
    let activity = g["playerActivity"].as_str();
    let own_team = match activity {
        Some("playing") => g["playerTeam"].as_str().or_else(|| old["ownTeam"].as_str()),
        None if ended => old["ownTeam"].as_str(),
        _ => None,
    };
    let evidence = json!({"id":id,"context":context,"peakClock":peak,"unscored":unscored,"short":short,"ownTeam":own_team});
    if ended
        && g["playerTeam"].is_null()
        && let Some(team) = own_team
    {
        g["playerTeam"] = json!(team);
    }
    g["lifecycleSeed"]["matchEvidence"] = evidence;
}

fn key(id: &Value) -> Option<String> {
    if let Some(s) = id.as_str().filter(|s| !s.is_empty() && *s != "0") {
        return Some(s.to_owned());
    }
    id.as_u64().filter(|n| *n > 0).map(|n| n.to_string())
}

pub fn recorded<'a>(history: &'a Value, id: &Value) -> Option<&'a str> {
    let id = key(id)?;
    history.as_array()?.iter().find(|r| r["id"] == id)?["result"].as_str()
}

pub fn remember(history: &mut Value, id: &Value, result: &str) {
    let Some(id) = key(id) else { return };
    if !history.is_array() {
        *history = json!([]);
    }
    let entries = history.as_array_mut().expect("initialized array");
    if entries.iter().any(|r| r["id"] == id) {
        return;
    }
    entries.push(json!({"id": id, "result":result}));
    if entries.len() > 128 {
        entries.remove(0);
    }
}

pub fn short(g: &Value) -> bool {
    g["lifecycleSeed"]["matchEvidence"]["short"] == true
}

pub fn unscored(g: &Value) -> bool {
    g["lifecycleSeed"]["matchEvidence"]["unscored"] == true
}

pub fn can_settle(g: &Value) -> bool {
    let evidence = &g["lifecycleSeed"]["matchEvidence"];
    g["connected"] == true
        && !unscored(g)
        && g["heroDemoMode"] != true
        && (post_game(g) || g["inGameScreen"] == true)
        && evidence["peakClock"]
            .as_i64()
            .is_some_and(|n| n >= MIN_GAME_SECONDS)
}

pub fn player_result(g: &Value) -> &'static str {
    if !post_game(g) || !can_settle(g) {
        return "";
    }
    match (g["winTeam"].as_str(), g["playerTeam"].as_str()) {
        (Some(winner @ ("radiant" | "dire")), Some(player @ ("radiant" | "dire"))) => {
            if winner == player { "win" } else { "lose" }
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn packet(id: &str, phase: &str, clock: Value) -> Value {
        json!({"map":{"matchid":id,"game_state":phase,"clock_time":clock,"win_team":"radiant"},
            "player":{"activity":"playing","team_name":"radiant","accountid":42},"hero":{"id":14}})
    }

    #[test]
    fn refunds_short_matches_and_preserves_real_wins_across_restarts_and_replays() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = Model::load(dir.path(), 37273, false).unwrap();
        m.config["protection"]["matchIntel"]["showStreamerStats"] = json!(true);
        m.config["protection"]["matchIntel"]["streamerMmr"] = json!(2000);
        m.ingest(&packet("11", "GAME_IN_PROGRESS", json!(299)));
        let mut abandoned = packet("11", "POST_GAME", json!(299));
        abandoned["map"]["match_outcome"] = json!(65);
        m.ingest(&abandoned);
        assert!(unscored(&m.state["gsi"]));
        assert_eq!(m.state["streamerStats"]["wins"], 0);
        assert_eq!(
            m.config["protection"]["matchIntel"]["streamerAccounts"][0]["mmr"],
            2000
        );
        m.ingest(&packet("12", "GAME_IN_PROGRESS", json!(2100)));
        crate::store::save(&dir.path().join("state.json"), &m.state).unwrap();
        crate::store::save(&dir.path().join("config.json"), &m.config).unwrap();
        let mut m = Model::load(dir.path(), 37273, false).unwrap();
        m.ingest(&json!({"map":{"game_state":"POST_GAME","win_team":"radiant","clock_time":0}}));
        assert_eq!(m.state["streamerStats"]["wins"], 1);
        assert_eq!(m.state["streamerStats"]["lastMatchId"], "12");
        m.ingest(&packet("13", "POST_GAME", json!(300)));
        m.ingest(&packet("12", "POST_GAME", json!(2100)));
        m.ingest(&packet("11", "POST_GAME", json!(300)));
        assert_eq!(m.state["streamerStats"]["wins"], 2);
        assert_eq!(
            m.config["protection"]["matchIntel"]["streamerAccounts"][0]["mmr"],
            2050
        );
    }

    #[test]
    fn distinguishes_unreported_time_new_matches_and_explicit_invalidations() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = Model::load(dir.path(), 37273, false).unwrap();
        m.ingest(&packet("20", "GAME_IN_PROGRESS", json!(1800)));
        m.ingest(&packet("21", "POST_GAME", Value::Null));
        assert!(!can_settle(&m.state["gsi"]));
        assert!(!unscored(&m.state["gsi"]));
        let mut post = packet("22", "POST_GAME", json!(1400));
        post["map"]["match_outcome"] = json!(65);
        m.ingest(&post);
        assert!(unscored(&m.state["gsi"]));
        assert_eq!(player_result(&m.state["gsi"]), "");
        let mut normal = packet("23", "POST_GAME", json!(1400));
        normal["map"]["win_team"] = json!("dire");
        m.ingest(&normal);
        assert_eq!(player_result(&m.state["gsi"]), "lose");
        normal["player"]["activity"] = json!("spectating");
        m.ingest(&normal);
        assert_eq!(player_result(&m.state["gsi"]), "");
    }
}
