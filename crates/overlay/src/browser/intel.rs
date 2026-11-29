//! Player badges and the Roshan timer are positioned alongside the game's top bar.
use super::{
    Document, HtmlElement, Parts, Rect, Reference, Result, Value, element, number, scaled, string,
    uri, visible,
};
use wasm_bindgen::JsCast;

fn child(parent: &HtmlElement, tag: &str, class: &str) -> Result<HtmlElement> {
    let selector = if class.is_empty() {
        tag.to_owned()
    } else {
        format!(":scope > .{class}")
    };
    if let Some(el) = parent.query_selector(&selector)? {
        return Ok(el.dyn_into()?);
    }
    let doc = parent.owner_document().ok_or("Missing document")?;
    let el = element(&doc, tag, class)?;
    if tag == "img" {
        el.set_attribute("alt", "")?;
        el.set_attribute("decoding", "async")?;
    }
    parent.append_child(&el)?;
    Ok(el)
}
pub(super) fn image(el: &HtmlElement, src: &str) -> Result<()> {
    if !src.is_empty() && el.get_attribute("src").as_deref() != Some(src) {
        el.set_attribute("src", src)?;
    }
    Ok(())
}
fn flag(code: &str) -> String {
    let code = code.to_ascii_lowercase();
    if let Some(svg) = super::flags::svg(&code) {
        format!("data:image/svg+xml;charset=utf-8,{}", uri(svg))
    } else {
        format!("https://flagcdn.com/w40/{code}.png")
    }
}
fn clock(seconds: f64) -> String {
    let sec = seconds.max(0.0).ceil() as u64;
    format!("{}:{:02}", sec / 60, sec % 60)
}
fn array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(super) fn spectator(gsi: &Value) -> bool {
    let phase = gsi["gameState"].as_str().unwrap_or("").to_ascii_uppercase();
    gsi["playerActivity"]
        .as_str()
        .is_some_and(|s| s.eq_ignore_ascii_case("spectating"))
        && gsi["leftGameView"] != true
        && (phase.contains("PRE_GAME") || phase.contains("GAME_IN_PROGRESS"))
        && ["activeMatchId", "matchId"]
            .iter()
            .any(|k| !string(&gsi[k]).is_empty() && gsi[k] != 0)
}
pub(super) struct Intel {
    parts: Parts,
    roshan: Option<HtmlElement>,
}
impl Intel {
    pub(super) fn new(doc: &Document) -> Result<Self> {
        Ok(Self {
            parts: Parts::new(doc, "matchIntel", "matchIntelSlot")?,
            roshan: None,
        })
    }
    pub(super) fn render(
        &mut self,
        doc: &Document,
        config: &Value,
        state: &Value,
        r: Reference,
        version: &str,
    ) -> Result<()> {
        let gsi = &state["gsi"];
        let phase = gsi["gameState"].as_str().unwrap_or("").to_ascii_uppercase();
        let pre = phase.contains("PRE_GAME");
        let live = phase.contains("GAME_IN_PROGRESS");
        let settings = if spectator(gsi) && !config["spectatorMatchIntel"].is_null() {
            &config["spectatorMatchIntel"]
        } else {
            &config["matchIntel"]
        };
        let clock_time = number(gsi.get("clockTime"), f64::NAN);
        let enabled = settings["enabled"] != false
            && gsi["connected"] == true
            && gsi["leftGameView"] != true
            && !["POST_GAME", "GAME_END", "DISCONNECT"]
                .iter()
                .any(|s| phase.contains(s))
            && (pre || live || phase.is_empty() && clock_time >= 0.0);
        let slots = array(
            config
                .get("matchIntelSlots")
                .filter(|v| !v.is_null())
                .unwrap_or(&config["topBarSlots"]),
        );
        self.parts.resize(doc, slots.len())?;
        if self.roshan.is_none() {
            let el = element(doc, "div", "roshanIntel")?;
            self.parts.root.append_child(&el)?;
            self.roshan = Some(el);
        }
        let intel = &state["matchIntel"];
        let players = array(&intel["players"]);
        let spectating_match = gsi["playerActivity"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("spectating"))
            && (pre || live)
            && players
                .iter()
                .any(|p| !string(&p["accountId"]).is_empty() && p["accountId"] != 0);
        let cutoff = number(settings.get("rankDisplayMinutes"), 12.0) * 60.0;
        let window = pre
            || settings["rankDisplayMode"] != "pre_game_only"
                && if clock_time >= 0.0 {
                    settings["rankDisplayMode"] == "full_game" || clock_time <= cutoff
                } else {
                    spectating_match
                };
        let show_name = enabled && window && settings["showPlayerRanks"] != false;
        let show_flag = enabled && window && settings["showPlayerFlags"] == true;
        let aegis = &intel["aegis"];
        let id = string(&aegis["accountId"]);
        let holder = players
            .iter()
            .rev()
            .find(|p| !id.is_empty() && string(&p["accountId"]) == id);
        let packet_slot = number(aegis.get("slot"), f64::NAN);
        let slot = number(holder.and_then(|p| p.get("slot")), packet_slot);
        let remaining = number(aegis.get("expiresAt"), f64::NAN) - clock_time;
        let show_aegis = enabled
            && live
            && remaining > 0.0
            && settings["showAegisTimer"] != false
            && settings["showAegisRoshan"] != false;
        for (index, (el, b)) in self.parts.nodes.iter().zip(slots).enumerate() {
            let b = Rect::from_json(b);
            scaled(
                el,
                Rect::top(
                    b.left + b.width / 2.0 - 44.0,
                    b.vertical + b.height + 5.0,
                    88.0,
                    58.0,
                ),
                r,
                false,
            )?;
            let rank = array(&intel["notablePlayers"])
                .iter()
                .rev()
                .find(|p| number(p.get("slot"), f64::NAN) == index as f64)
                .unwrap_or(&Value::Null);
            let name = rank["name"].as_str().unwrap_or("").trim();
            let badge = child(el, "div", "nameBadge")?;
            let text = child(&badge, "span", "")?;
            text.set_text_content(Some(name));
            let font = match name.encode_utf16().count() {
                0..=7 => 11,
                8..=10 => 10,
                11..=14 => 9,
                15..=18 => 8,
                _ => 7,
            };
            text.style()
                .set_property("font-size", &format!("{font}px"))?;
            badge.set_title(name);
            badge.set_hidden(!show_name || name.is_empty());
            let code = rank["countryCode"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_ascii_uppercase();
            let valid = code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase());
            let flag_badge = child(el, "div", "flagBadge")?;
            let icon = child(&flag_badge, "img", "")?;
            if valid {
                image(&icon, &flag(&code))?;
                icon.set_attribute("alt", &format!("{code} flag"))?;
            } else {
                icon.set_attribute("alt", "")?;
            }
            flag_badge.set_title(if valid { &code } else { "" });
            flag_badge.set_hidden(!show_flag || !valid);
            let aegis_badge = child(el, "div", "aegisBadge")?;
            image(
                &child(&aegis_badge, "img", "")?,
                &format!("/assets/aegis.png?v={version}"),
            )?;
            let has_aegis = show_aegis && slot == index as f64;
            let time = if has_aegis {
                clock(remaining.min(300.0))
            } else {
                String::new()
            };
            child(&aegis_badge, "span", "")?.set_text_content(Some(&time));
            aegis_badge.set_hidden(!has_aegis);
            visible(el, !badge.hidden() || !flag_badge.hidden() || has_aegis)?;
        }
        if let Some(el) = self.roshan.as_ref() {
            let status = &intel["roshanStatus"];
            let show = enabled
                && settings["showRoshanTimer"] != false
                && settings["showAegisRoshan"] != false
                && !status.is_null()
                && status["phase"] != "possible";
            if show {
                let early = if status["phase"] == "window" {
                    "0:00".to_owned()
                } else {
                    clock(number(status.get("earliestRemaining"), 0.0))
                };
                let late = clock(number(status.get("latestRemaining"), 0.0));
                image(
                    &child(el, "img", "")?,
                    &format!("/assets/roshan.png?v={version}"),
                )?;
                child(el, "span", "")?.set_text_content(Some(&format!("{early}-{late}")));
                let left = slots
                    .iter()
                    .map(Rect::from_json)
                    .min_by(|a, b| a.left.total_cmp(&b.left));
                let (x, y) = left
                    .map(|b| ((b.left - 230.0).max(0.0), b.vertical + 6.0))
                    .unwrap_or((318.0, 6.0));
                let offset = &settings["overlayPositions"]["roshanTimer"];
                scaled(
                    el,
                    Rect::top(
                        x + number(offset.get("x"), 0.0),
                        y + number(offset.get("y"), 0.0),
                        145.0,
                        34.0,
                    ),
                    r,
                    false,
                )?;
            }
            visible(el, show)?;
        }
        Ok(())
    }
}
