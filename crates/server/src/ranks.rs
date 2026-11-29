//! OpenDota rank and flag enrichment, cached by Dota account ID.
use crate::{App, Model, now};
use dota_game_core::players;
use reqwest::Client;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    io,
    time::{Duration, Instant},
};
fn cfg(m: &Model) -> &Value {
    &m.config["protection"][if m.state["gsi"]["playerActivity"] == "spectating" {
        "spectatorMatchIntel"
    } else {
        "matchIntel"
    }]
}
fn finished(g: &Value) -> bool {
    let state = g["gameState"].as_str().unwrap_or("");
    g["leftGameView"] == true
        || ["POST_GAME", "GAME_END", "DISCONNECT"]
            .iter()
            .any(|s| state.contains(s))
}
pub fn notable(m: &Model) -> Vec<Value> {
    let c = cfg(m);
    if finished(&m.state["gsi"])
        || c["enabled"] == false
        || (c["showPlayerRanks"] != true && c["showPlayerFlags"] != true)
    {
        return vec![];
    }
    players::notable(
        &m.state["matchIntel"]["players"],
        &m.ranks,
        &m.config["protection"]["matchIntel"]["customPlayers"],
    )
}
fn desired(m: &Model) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    let own = &m.config["protection"]["matchIntel"];
    let c = cfg(m);
    let g = &m.state["gsi"];
    if own["showStreamerStats"] == true
        && own["showStreamerRankMedal"] == true
        && matches!(
            own["streamerMedalSource"].as_str(),
            None | Some("auto" | "account")
        )
        && let Some(id) = players::account(&m.state["streamerStats"]["streamerAccountId"])
    {
        ids.insert(id);
    }
    if c["enabled"] == false
        || (c["showPlayerRanks"] != true && c["showPlayerFlags"] != true)
        || finished(g)
    {
        return ids;
    }
    let game = g["gameState"].as_str().unwrap_or("");
    let preg = game.contains("PRE_GAME");
    let time = g["clockTime"]
        .as_f64()
        .or_else(|| g["clockTime"].as_str()?.parse().ok())
        .unwrap_or(0.);
    let mode = c["rankDisplayMode"].as_str().unwrap_or("minutes");
    let spectating =
        g["playerActivity"] == "spectating" && (preg || game.contains("GAME_IN_PROGRESS"));
    if !preg
        && (mode == "pre_game_only"
            || (time < 0. && !spectating)
            || (mode != "full_game"
                && time > c["rankDisplayMinutes"].as_f64().unwrap_or(12.) * 60.))
    {
        return ids;
    }
    for row in m.state["matchIntel"]["players"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let Some(id) = players::account(&row["accountId"]) {
            ids.insert(id);
        }
    }
    ids
}
async fn fetch(client: &Client, root: &str, id: u32) -> io::Result<Value> {
    let mut response = client
        .get(format!("{root}/players/{id}"))
        .send()
        .await
        .map_err(io::Error::other)?
        .error_for_status()
        .map_err(io::Error::other)?;
    let mut data = vec![];
    while let Some(chunk) = response.chunk().await.map_err(io::Error::other)? {
        if data.len() + chunk.len() > 2 * 1024 * 1024 {
            return Err(io::Error::other("Player profile too large"));
        }
        data.extend_from_slice(&chunk);
    }
    let doc: Value = serde_json::from_slice(&data)?;
    let profile = &doc["profile"];
    let code = profile["loccountrycode"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let positive = |v: &Value| {
        v.as_f64()
            .or_else(|| v.as_str()?.parse().ok())
            .filter(|n| n.is_finite() && *n > 0.)
            .map(|n| n as u64)
    };
    Ok(
        json!({"rankTier":positive(&doc["rank_tier"]),"leaderboardRank":positive(&doc["leaderboard_rank"]),"countryCode":if code.len()==2 && code.bytes().all(|b|b.is_ascii_uppercase()){Some(code)}else{None},"name":profile["name"].as_str().filter(|s|!s.is_empty()).or(profile["personaname"].as_str()).unwrap_or("").chars().take(40).collect::<String>()}),
    )
}
pub async fn run(app: App) {
    if std::env::var("DOTASTREAMKIT_SKIP_RANK_LOOKUPS").as_deref() == Ok("1") {
        return;
    }
    let Ok(client) = Client::builder()
        .user_agent("DotaStreamKit/1.0")
        .timeout(Duration::from_secs(7))
        .build()
    else {
        return;
    };
    let mut cache: HashMap<u32, Instant> = HashMap::new();
    loop {
        app.rank_work.notified().await;
        let wanted = desired(&*app.model.lock().await);
        for id in wanted {
            if cache.get(&id).is_some_and(|t| *t > Instant::now()) {
                continue;
            }
            let result = fetch(&client, "https://api.opendota.com/api", id).await;
            let ttl = if result.is_ok() {
                Duration::from_secs(12 * 3600)
            } else {
                Duration::from_secs(15 * 60)
            };
            cache.insert(id, Instant::now() + ttl);
            let Ok(row) = result else { continue };
            if let Err(e) = app
                .change(|m| {
                    m.ranks[id.to_string()] = row.clone();
                    if m.state["streamerStats"]["streamerAccountId"] == id {
                        let stats = &mut m.state["streamerStats"];
                        stats["accountRankTier"] = row["rankTier"].clone();
                        stats["accountLeaderboardRank"] = row["leaderboardRank"].clone();
                        stats["accountRankCheckedAt"] = json!(now());
                    }
                    m.state["matchIntel"]["notablePlayers"] = json!(notable(m));
                    Ok(())
                })
                .await
            {
                eprintln!("Player rank update: {e}");
            }
        }
        cache.retain(|_, ttl| *ttl > Instant::now());
    }
}
