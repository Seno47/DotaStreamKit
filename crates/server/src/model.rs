//! Persistent application model used by the native HTTP routes and event stream.
use crate::{now, store};
use dota_game_core::{gsi, intel, players, protection, stats, stream_settings, summary};
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const CONFIG: &str = include_str!("../../../src/default-config.json");
const STATE: &str = include_str!("../../../src/default-state.json");
pub(crate) fn normalize_config(config: &mut Value, defaults: &Value) {
    let ms = chrono::Utc::now().timestamp_millis() as u64;
    for key in [
        "deployment",
        "broadcast",
        "twitch",
        "ui",
        "predictions",
        "spectatorPredictions",
        "updates",
    ] {
        dota_game_core::config::section(key, &mut config[key], &defaults[key], cfg!(windows), ms);
    }
    for key in ["dota", "protection"] {
        if !config[key].is_object() {
            config[key] = defaults[key].clone();
        }
    }
    for key in ["matchIntel", "spectatorMatchIntel"] {
        if !config["protection"][key].is_object() {
            config["protection"][key] = defaults["protection"][key].clone();
        }
        dota_game_core::config::section(
            key,
            &mut config["protection"][key],
            &Value::Null,
            cfg!(windows),
            ms,
        );
    }
}
fn matches_one(v: &Value, allowed: &[&str]) -> bool {
    v.as_str().is_some_and(|s| allowed.contains(&s))
}
fn timestamp(value: &Value) -> Option<f64> {
    chrono::DateTime::parse_from_rfc3339(value.as_str()?)
        .ok()
        .map(|d| d.timestamp_millis() as f64)
}
fn redact(doc: &Value) -> Value {
    let mut v = doc.clone();
    for (group, key) in [("twitch", "clientSecret"), ("dota", "gsiToken")] {
        v[group][key] = json!(if doc[group][key].as_str().is_some_and(|s| !s.is_empty()) {
            "********"
        } else {
            ""
        });
    }
    v
}
pub(crate) fn valid_token(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn token() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Clone)]
pub struct Model {
    pub highlight_tracker: crate::highlights::Tracker,
    pub config: Value,
    pub state: Value,
    queue: Value,
    pub dir: PathBuf,
    pub network: bool,
    pub port: u16,
    pub token: Value,
    pub stream: Value,
    pub ranks: Value,
    pub auth_error: Option<String>,
    pub validated: Option<std::time::Instant>,
}
impl Model {
    pub fn load(dir: &Path, port: u16, server_password_configured: bool) -> io::Result<Self> {
        let cfg_file = dir.join("config.json");
        let state_file = dir.join("state.json");
        let mut defaults: Value = serde_json::from_str(CONFIG)?;
        defaults["twitch"]["redirectUri"] =
            json!(format!("http://localhost:{port}/auth/twitch/callback"));
        let mut config = store::load(&cfg_file, &defaults)?;
        dota_game_core::legacy_geometry::migrate(
            &mut config["protection"],
            &defaults["protection"],
        );
        normalize_config(&mut config, &defaults);
        if !valid_token(&config["dota"]["gsiToken"]) {
            config["dota"]["gsiToken"] = json!(token()?);
        }
        store::save(&cfg_file, &config)?;
        let initial: Value = serde_json::from_str(STATE)?;
        let mut state = store::load(&state_file, &initial)?;
        let legacy = state
            .as_object_mut()
            .and_then(|obj| obj.remove("twitchToken"))
            .filter(|v| !v.is_null());
        if let Some(legacy) = legacy {
            let token_path = dir.join("twitch-token.json");
            let dedicated = store::load(&token_path, &json!({}))?;
            if dedicated.as_object().is_some_and(|o| o.is_empty()) {
                store::save(&token_path, &legacy)?;
            }
            store::save(&state_file, &state)?;
            let backup = dir.join("state.json.bak");
            if backup.exists() {
                fs::remove_file(backup)?;
            }
        }
        let previous = state["gsi"].take();
        state["gsi"] = initial["gsi"].clone();
        for key in ["draftCycle", "spectatorCycle"] {
            state["gsi"][key] = json!(previous[key].as_u64().unwrap_or(0));
        }
        state["gsi"]["lifecycleSeed"] = if previous["lifecycleSeed"].is_object() {
            previous["lifecycleSeed"].clone()
        } else {
            let mut seed = json!({});
            for key in [
                "gameState",
                "playerActivity",
                "clockTime",
                "matchId",
                "activeMatchId",
                "lastSeenAt",
            ] {
                seed[key] = previous[key].clone();
            }
            seed
        };
        let previous = state["matchIntel"].take();
        state["matchIntel"] = initial["matchIntel"].clone();
        for key in [
            "contextKey",
            "matchId",
            "expiredAegisHolderKey",
            "aegisHolderAbsenceConfirmed",
            "lastAegisPickupEventKey",
            "aegisPickupSignalActive",
            "lastRoshanEventKey",
            "roshanSignalActive",
        ] {
            if let Some(v) = previous.get(key) {
                state["matchIntel"][key] = v.clone();
            }
        }
        state["startedAt"] = json!(now());
        state["streamerStats"] = stats::normalize(&state["streamerStats"]);
        state["dota"] = initial["dota"].clone();
        state["twitch"] = initial["twitch"].clone();
        state["update"]["currentVersion"] = json!(env!("CARGO_PKG_VERSION"));
        state["update"]["checking"] = json!(false);
        for key in [
            "activePredictionSyncedAt",
            "lastAutoPredictionAttempt",
            "autoPredictionSuppressedKey",
        ] {
            state[key] = Value::Null;
        }
        if !state["events"].is_array() {
            state["events"] = json!([]);
        }
        let network = config["deployment"]["mode"] == "server" && server_password_configured;
        let mut model = Self {
            highlight_tracker: Default::default(),
            config,
            state,
            queue: json!({}),
            dir: dir.into(),
            network,
            port,
            token: store::load(&dir.join("twitch-token.json"), &json!({}))?,
            stream: Value::Null,
            ranks: json!({}),
            auth_error: None,
            validated: None,
        };
        crate::twitch_auth::hydrate(&mut model);
        model.masks();
        Ok(model)
    }
    pub fn event(&mut self, kind: &str, message: impl Into<String>) {
        if let Some(events) = self.state["events"].as_array_mut() {
            events.insert(
                0,
                json!({"at":now(),"type":kind,"message":message.into(),"data":null}),
            );
            events.truncate(200);
        }
    }
    pub fn guard_twitch_changes(&mut self, old: &Self) -> io::Result<()> {
        let before = &old.config["twitch"];
        let next = &mut self.config["twitch"];
        let channel = before["channelMode"] != next["channelMode"]
            || before["targetChannelLogin"] != next["targetChannelLogin"]
            || before["targetBroadcasterId"] != next["targetBroadcasterId"];
        let client = before["clientId"] != next["clientId"];
        if !channel && !client {
            return Ok(());
        }
        if matches!(
            old.state["activePrediction"]["status"].as_str(),
            Some("ACTIVE" | "LOCKED")
        ) {
            return Err(io::Error::other(
                "Resolve or cancel the active prediction before changing Twitch settings",
            ));
        }
        if client {
            self.token = json!({});
            self.validated = None;
            self.auth_error = None;
        }
        self.state["delayedChat"] = Value::Null;
        self.stream = Value::Null;
        if channel && next["channelMode"] == "personal" {
            let id = self.token["broadcasterId"].as_str().unwrap_or("");
            let login = self.token["broadcasterLogin"].as_str().unwrap_or("");
            next["targetBroadcasterId"] = json!(id);
            next["targetBroadcasterLogin"] = json!(login);
            next["targetChannelLogin"] = json!(login);
        } else if channel {
            next["targetBroadcasterId"] = json!("");
            next["targetBroadcasterLogin"] = json!("");
        }
        crate::twitch_auth::hydrate(self);
        Ok(())
    }
    pub fn persist(&self, old: &Self, mut writes: crate::transaction::Writes) -> io::Result<()> {
        if self.token != old.token {
            if self.token["accessToken"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
            {
                crate::transaction::json_file(
                    &self.dir,
                    &mut writes,
                    "twitch-token.json",
                    &self.token,
                )?;
            } else {
                writes.push(("twitch-token.json.bak".into(), b"{}".to_vec()));
                writes.push(("twitch-token.json".into(), b"{}".to_vec()));
            }
        }
        let config = self.config != old.config;
        let state = self.state != old.state;
        if writes.is_empty() && !(config && state) {
            return if config {
                store::save(&self.dir.join("config.json"), &self.config)
            } else if state {
                store::save(&self.dir.join("state.json"), &self.state)
            } else {
                Ok(())
            };
        }
        if config {
            crate::transaction::json_file(&self.dir, &mut writes, "config.json", &self.config)?;
        }
        if state {
            crate::transaction::json_file(&self.dir, &mut writes, "state.json", &self.state)?;
        }
        crate::transaction::commit(&self.dir, writes)
    }
    pub fn snapshot(&self) -> Value {
        let mut state = self.state.clone();
        if let Some(obj) = state.as_object_mut() {
            obj.remove("twitchToken");
            obj.remove("pendingMatchHistory");
            obj.remove("recentMatchResults");
            obj.remove("delayedChat");
        }
        state["streamerStats"] = summary::streamer(
            &state["streamerStats"],
            &self.config["protection"]["matchIntel"],
            &state["twitch"]["isLive"],
        );
        if let Some(events) = state["events"].as_array_mut() {
            events.truncate(50);
        }
        json!({"version":env!("CARGO_PKG_VERSION"),"platform":if cfg!(windows){"win32"}else if cfg!(target_os="macos"){"darwin"}else{"linux"},
            "serverNetworkingEnabled":self.network,"menuMmrOcrSupport":crate::screen::support(),
            "config":redact(&self.config),"state":state})
    }
    pub fn presence(&mut self, running: bool) -> bool {
        let old = self.state["protection"].clone();
        let mut changed = self.state["dota"]["processRunning"] != running;
        self.state["dota"] = json!({"processRunning":running,"processCheckedAt":now()});
        let gsi = &mut self.state["gsi"];
        let age =
            timestamp(&gsi["lastSeenAt"]).map(|t| chrono::Utc::now().timestamp_millis() as f64 - t);
        if gsi["connected"] == true && age.is_none_or(|ms| ms >= 60000.0) {
            changed = true;
            for k in [
                "gameState",
                "playerActivity",
                "playerActivitySource",
                "activityDebug",
                "draftActiveTeam",
                "ownTeamPickedHeroCount",
                "enemyTeamPickedHeroCount",
                "ownPickPhaseTargetCount",
                "ownPickPhaseSource",
            ] {
                gsi[k] = Value::Null;
            }
            for k in [
                "connected",
                "playerHeroPicked",
                "ownPickPhaseEnded",
                "inGameScreen",
                "leftGameView",
                "heroDemoMode",
            ] {
                gsi[k] = json!(false);
            }
        }
        if self.state["gsi"]["connected"] == false && age.is_some_and(|ms| ms >= 60000.) {
            crate::prediction_worker::disconnected(self);
        }
        self.masks();
        changed || self.state["protection"] != old
    }
    pub fn masks(&mut self) {
        let gsi = &self.state["gsi"];
        let updated = protection::update(
            &self.config["protection"],
            gsi,
            &self.state["dota"]["processRunning"],
            &self.queue,
            chrono::Utc::now().timestamp_millis() as f64,
            timestamp(&gsi["lastSeenAt"]).unwrap_or(f64::NAN),
        );
        self.state["protection"] = updated["protection"].clone();
        self.queue = updated["queueAuto"].clone();
    }
    pub fn update_config(&mut self, patch: &Value) {
        let mut patch = patch.clone();
        if let Some(fields) = patch.as_object_mut() {
            fields.retain(|key, val| !self.config[key].is_object() || val.is_object());
        }
        if let Some(obj) = patch.get_mut("dota").and_then(Value::as_object_mut) {
            obj.remove("gsiToken");
        }
        if patch["twitch"]["clientSecret"] == "********" {
            patch["twitch"]
                .as_object_mut()
                .unwrap()
                .remove("clientSecret");
        }
        store::merge(&mut self.config, &patch);
        normalize_config(
            &mut self.config,
            &serde_json::from_str(CONFIG).expect("bundled defaults"),
        );
        crate::twitch_auth::hydrate(self);
        if self.config["broadcast"]["highlights"] != true {
            self.highlight_tracker = Default::default();
        }
        self.masks();
    }
    pub fn update_protection(&mut self, body: &Value) {
        let p = &mut self.config["protection"];
        for k in [
            "manualDraft",
            "manualMinimap",
            "manualTopBar",
            "manualQueue",
            "autoQueue",
            "autoMinimap",
            "autoDraft",
        ] {
            if body[k].is_boolean() {
                p[k] = body[k].clone();
            }
        }
        for (k, allowed) in [
            ("queueMode", &["partial", "full"][..]),
            ("queueAutoMode", &["search", "menu_search"]),
            ("minimapSize", &["normal", "large"]),
            ("minimapStyle", &["realistic", "simple", "empty"]),
            ("minimapSide", &["left", "right"]),
            ("draftHideMode", &["all", "streamer_team"]),
        ] {
            if matches_one(&body[k], allowed) {
                p[k] = body[k].clone();
                if k == "queueAutoMode" {
                    p["queueAutoModeVersion"] = json!(2);
                }
            }
        }
        for k in ["matchIntel", "spectatorMatchIntel"] {
            if body[k].is_object() {
                store::merge(&mut p[k], &body[k]);
                dota_game_core::config::section(k, &mut p[k], &Value::Null, cfg!(windows), 0);
            }
        }
        self.masks();
    }
    pub fn ingest(&mut self, packet: &Value) {
        let now = now();
        let roster = players::collect(packet);
        let list = json!(roster);
        let account = self.state["streamerStats"]["streamerAccountId"].clone();
        let streamer = roster
            .iter()
            .find(|p| !account.is_null() && p["accountId"] == account)
            .unwrap_or(&Value::Null);
        let previous = &self.state["gsi"];
        let mut gsi = gsi::snapshot(previous, packet, &list, streamer, &account, &now);
        crate::match_result::observe(
            previous,
            &mut gsi,
            packet,
            &self.state["recentMatchResults"],
        );
        let match_id = dota_game_core::automation::match_id(&gsi);
        let history = &self.state["recentMatchResults"];
        let result = if crate::match_result::recorded(history, &match_id).is_some() {
            ""
        } else {
            crate::match_result::player_result(&gsi)
        };
        if crate::match_result::unscored(&gsi) {
            crate::match_result::remember(
                &mut self.state["recentMatchResults"],
                &match_id,
                "unscored",
            );
        }
        let own = &mut self.config["protection"]["matchIntel"];
        let player = &packet["player"];
        if gsi["playerActivity"] == "playing"
            && gsi["activityDebug"]["fallback"]["localPlayerPayload"] == true
            && let Some(id) = [
                "accountid",
                "account_id",
                "accountId",
                "steamid",
                "steam_id",
            ]
            .into_iter()
            .find_map(|k| player.get(k).and_then(players::account))
        {
            let stats = &mut self.state["streamerStats"];
            if stats["streamerAccountId"] != id {
                stats["streamerAccountId"] = json!(id);
                stats["lastStreamerAccountId"] = json!(id);
                for k in [
                    "accountRankTier",
                    "accountLeaderboardRank",
                    "accountRankCheckedAt",
                ] {
                    stats[k] = Value::Null;
                }
            }
            let accounts = own["streamerAccounts"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            if !accounts.iter().any(|a| a["accountId"] == id) {
                let mut entry = json!({"accountId":id,"boundAt":now,"label":stream_settings::repair(["name","player_name","personaname"].into_iter().find_map(|k|player[k].as_str().filter(|s|!s.is_empty())).unwrap_or(""))});
                for (to, from) in [
                    ("mmr", "streamerMmr"),
                    ("goalMmr", "streamerGoalMmr"),
                    ("goalStartMmr", "streamerGoalStartMmr"),
                ] {
                    entry[to] = if accounts.is_empty() {
                        own[from].clone()
                    } else {
                        json!(0)
                    };
                }
                own["streamerAccounts"].as_array_mut().unwrap().push(entry);
                stream_settings::normalize(own);
            }
        }
        let applied = stats::apply(
            &self.state["streamerStats"],
            own,
            result,
            &match_id,
            &now,
            self.state["twitch"]["isLive"] != false,
        );
        if applied["changed"] == true {
            crate::match_result::remember(
                &mut self.state["recentMatchResults"],
                &match_id,
                "counted",
            );
        }
        self.state["streamerStats"] = applied["state"].clone();
        if applied["configChanged"] == true {
            *own = applied["config"].clone();
        }
        let mut intel = intel::update(&self.state["matchIntel"], packet, &gsi, &roster);
        crate::highlights::observe(self, packet, &gsi, &intel);
        let cfg = if gsi["playerActivity"] == "spectating" {
            &self.config["protection"]["spectatorMatchIntel"]
        } else {
            &self.config["protection"]["matchIntel"]
        };
        let playing = gsi["gameState"]
            .as_str()
            .is_some_and(|s| s.contains("GAME_IN_PROGRESS"))
            && gsi["leftGameView"] != true;
        if !playing || cfg["enabled"] == false || cfg["showRoshanTimer"] == false {
            intel["roshan"] = Value::Null;
            intel["roshanStatus"] = Value::Null;
        }
        if !playing || cfg["enabled"] == false || cfg["showAegisTimer"] == false {
            intel["aegis"] = Value::Null;
        }
        let game = gsi["gameState"].as_str().unwrap_or("");
        if cfg["enabled"] == false
            || gsi["leftGameView"] == true
            || ["POST_GAME", "GAME_END", "DISCONNECT"]
                .iter()
                .any(|p| game.contains(p))
        {
            intel = json!({"contextKey":gsi["matchContextKey"],"matchId":if !gsi["activeMatchId"].is_null(){&gsi["activeMatchId"]}else{&gsi["matchId"]},"players":list,"notablePlayers":[],"roshan":null,"roshanStatus":null,"aegis":null});
        }
        self.state["matchIntel"] = intel;
        let previous = self.state["gsi"].take();
        self.state["gsi"] = gsi;
        crate::match_history::enqueue(self);
        crate::prediction_worker::observe(self, &previous);
        self.state["matchIntel"]["notablePlayers"] = json!(crate::ranks::notable(self));
        self.masks();
    }
}
