//! Streamer rank, MMR, and session record widgets share one layout in menu and match views.
use super::{
    Document, HtmlElement, Rect, Reference, Result, Value, intel::spectator, number, required,
    scaled, string, uri, visible,
};
use std::collections::HashMap;
use wasm_bindgen::{JsCast, JsValue};

pub(super) struct Widget {
    pub root: HtmlElement,
    prefix: &'static str,
    markup: &'static str,
    parts: HashMap<String, HtmlElement>,
}
impl Widget {
    pub fn new(
        doc: &Document,
        id: &str,
        prefix: &'static str,
        markup: &'static str,
    ) -> Result<Self> {
        Ok(Self {
            root: required(doc, id)?,
            prefix,
            markup,
            parts: HashMap::new(),
        })
    }
    pub fn prepare(&mut self) -> Result<()> {
        if self.parts.is_empty() {
            let html: String = self.markup.lines().map(str::trim).collect();
            self.root.set_inner_html(&html);
            let elements = self.root.get_elements_by_tag_name("*");
            for i in 0..elements.length() {
                if let Some(el) = elements.item(i) {
                    let el: HtmlElement = el.dyn_into()?;
                    if let Some(key) = el.class_name().strip_prefix(self.prefix) {
                        self.parts.insert(key.to_owned(), el);
                    }
                }
            }
        }
        Ok(())
    }
    pub fn part(&self, key: &str) -> Result<&HtmlElement> {
        self.parts
            .get(key)
            .ok_or_else(|| JsValue::from_str(&format!("Missing {}{key}", self.prefix)))
    }
    pub fn line(&self, key: &str, text: &str, show: bool) -> Result<()> {
        let el = self.part(key)?;
        if el.text_content().as_deref() != Some(text) {
            el.set_text_content(Some(text));
        }
        el.set_hidden(!show);
        Ok(())
    }
}
pub(super) struct View<'a> {
    pub settings: &'a Value,
    pub stats: &'a Value,
    pub available: bool,
    pub live: bool,
    pub draft: bool,
    pub right: bool,
}
impl<'a> View<'a> {
    pub fn new(config: &'a Value, state: &'a Value) -> Self {
        let gsi = &state["gsi"];
        let prot = &state["protection"];
        let spectating = spectator(gsi);
        let settings = if spectating && !config["spectatorMatchIntel"].is_null() {
            &config["spectatorMatchIntel"]
        } else {
            &config["matchIntel"]
        };
        let phase = gsi["gameState"].as_str().unwrap_or("").to_ascii_uppercase();
        let draft = prot["draft"] == true
            || prot["topBar"] == true
            || ["HERO_SELECTION", "STRATEGY_TIME", "TEAM_SHOWCASE", "DRAFT"]
                .iter()
                .any(|s| phase.contains(s));
        let available = settings["showStreamerStats"] == true
            && !["POST_GAME", "GAME_END", "DISCONNECT"]
                .iter()
                .any(|s| phase.contains(s))
            && (gsi["connected"] == true && gsi["leftGameView"] != true
                || ["queue", "draft", "topBar"].iter().any(|s| prot[s] == true)
                || state["dota"]["processRunning"] != false);
        Self {
            settings,
            stats: &state["streamerStats"],
            available,
            live: !spectating && (phase.contains("PRE_GAME") || phase.contains("GAME_IN_PROGRESS")),
            draft,
            right: config["minimapSide"] == "right",
        }
    }
    pub fn place(
        &self,
        root: &HtmlElement,
        reference: Reference,
        mut b: Rect,
        offset: &Value,
    ) -> Result<()> {
        let dx = number(offset.get("x"), 0.0);
        let dy = number(offset.get("y"), 0.0);
        b.left += dx;
        b.vertical += if self.live { -dy } else { dy };
        b.bottom = self.live;
        scaled(root, b, reference, false)
    }
}
pub(super) fn formatted_mmr(v: f64) -> String {
    let digits = (v.max(0.0).trunc() as u64).to_string();
    let mut formatted = String::new();
    for (i, c) in digits.char_indices() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(c);
    }
    formatted
}
pub(super) fn render(
    widget: &mut Widget,
    view: &View<'_>,
    reference: Reference,
    version: &str,
) -> Result<()> {
    let s = view.settings;
    let stats = view.stats;
    if !view.available {
        return visible(&widget.root, false);
    }
    widget.prepare()?;
    let positions = ["left", "right", "bottom", "top"];
    let pos_key = if view.live {
        "streamerWinLossGamePosition"
    } else {
        "streamerWinLossMenuPosition"
    };
    let position = [pos_key, "streamerWinLossPosition"]
        .into_iter()
        .find_map(|k| s[k].as_str().filter(|p| positions.contains(p)))
        .unwrap_or("left");
    for p in positions {
        widget
            .root
            .class_list()
            .toggle_with_force(&format!("winLossPosition-{p}"), position == p)?;
    }
    let id = string(&stats["medal"]["id"]);
    widget
        .root
        .class_list()
        .toggle_with_force("calibrationMedal", id == "calibration")?;
    let hidden = view.draft && s["hideStreamerStatsDuringDraft"] != false;
    let medal = !hidden
        && s["showStreamerRankMedal"] != false
        && !id.is_empty()
        && stats["medal"]["id"] != 0;
    widget.part("MedalWrap")?.set_hidden(!medal);
    let stars = number(stats["medal"].get("stars"), 0.0).clamp(0.0, 5.0);
    widget.part("Pips")?.set_hidden(!medal || stars <= 0.0);
    if medal {
        super::intel::image(
            widget.part("Medal")?,
            &format!("/assets/rank-medal-{}.png?v={version}", uri(&id)),
        )?;
        if stars > 0.0 {
            super::intel::image(
                widget.part("Pips")?,
                &format!("/assets/rank-pip-{stars}.png?v={version}"),
            )?;
        }
    }
    let gap = if medal && matches!(id.as_str(), "0" | "1" | "2" | "3") {
        "7px"
    } else {
        "0px"
    };
    widget
        .root
        .style()
        .set_property("--streamer-medal-gap-offset", gap)?;
    let record = !hidden && s["showStreamerWinLoss"] != false;
    if record {
        for (node, key) in [("WinNumber", "wins"), ("LossNumber", "losses")] {
            widget
                .part(node)?
                .set_text_content(Some(&number(stats.get(key), 0.0).max(0.0).to_string()));
        }
    }
    widget.part("WinLoss")?.set_hidden(!record);
    let rank = number(stats.get("accountLeaderboardRank"), 0.0);
    let leaderboard = medal && (1.0..=25000.0).contains(&rank);
    if leaderboard {
        widget
            .part("Leaderboard")?
            .set_text_content(Some(&format!("#{}", rank.trunc())));
    }
    widget.part("Leaderboard")?.set_hidden(!leaderboard);
    widget
        .root
        .class_list()
        .toggle_with_force("hasLeaderboard", leaderboard)?;
    let current = number(stats.get("currentMmr"), 0.0);
    let mmr = if current == 0.0 {
        number(s.get("streamerMmr"), 0.0)
    } else {
        current
    };
    let show_mmr = !hidden && s["showStreamerMmr"] != false && mmr > 0.0;
    if show_mmr {
        widget
            .part("Mmr")?
            .set_text_content(Some(&formatted_mmr(mmr)));
    }
    widget.part("Mmr")?.set_hidden(!show_mmr);
    widget.part("MmrLine")?.set_hidden(!show_mmr);
    if !(medal || record || show_mmr) {
        return visible(&widget.root, false);
    }
    widget
        .root
        .class_list()
        .toggle_with_force("mainMenuScale", !view.live)?;
    widget
        .root
        .class_list()
        .toggle_with_force("liveGameScale", view.live)?;
    let (x, y, offset) = match (view.live, view.right) {
        (true, r) => (if r { 302.0 } else { 1390.0 }, 8.0, "streamerStatsGame"),
        (false, r) => (if r { 1500.0 } else { 1276.0 }, 18.0, "streamerStatsMenu"),
    };
    let width = match (view.live, position) {
        (true, "right") => 330.0,
        (false, "right") => 250.0,
        (true, _) => 260.0,
        _ => 170.0,
    };
    let height = match (view.live, position) {
        (true, "top" | "bottom") => 178.0,
        (true, _) | (false, "top" | "bottom") => 150.0,
        _ => 116.0,
    };
    view.place(
        &widget.root,
        reference,
        Rect::top(x, y, width, height),
        &s["overlayPositions"][offset],
    )?;
    visible(&widget.root, true)
}
