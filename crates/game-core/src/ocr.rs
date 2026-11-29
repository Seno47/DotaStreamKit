//! Extracts an MMR reading from the labeled portion of a menu screenshot.
use crate::json::{contains_one, number, text, truthy};
use serde_json::{Value, json};

fn numeric_line(input: &str) -> Option<&str> {
    let s = input.trim();
    if !s.starts_with(|c: char| c.is_ascii_digit()) || !s.ends_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    s.chars()
        .all(|c| c.is_ascii_digit() || c.is_whitespace() || ",.'’".contains(c))
        .then_some(s)
}

fn candidate(s: &str) -> Option<u32> {
    s.bytes()
        .filter(u8::is_ascii_digit)
        .try_fold(0u32, |n, c| {
            n.checked_mul(10)?.checked_add((c - b'0').into())
        })
        .filter(|n| (1..=99999).contains(n))
}

/// Reads labeled English and Russian numbers, including grouped thousands.
///
/// ```
/// assert_eq!(dota_game_core::ocr::parse_mmr("2 869\nРейтинг"), Some(2869));
/// assert_eq!(dota_game_core::ocr::parse_mmr("Rank confidence 50%"), None);
/// ```
pub fn parse_mmr(source: &str) -> Option<u32> {
    let lines: Vec<_> = source.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let line = line.trim().to_lowercase();
        for marker in ["рейтинг", "rating", "mmr"] {
            let digits = if let Some(rest) = line.strip_prefix(marker) {
                let rest = rest.trim_start();
                let rest = rest
                    .strip_prefix([':', '=', '-', '–', '—'])
                    .unwrap_or(rest)
                    .trim();
                if rest.is_empty() {
                    let before = i.checked_sub(1).and_then(|n| numeric_line(lines[n]));
                    before.or_else(|| lines.get(i + 1).and_then(|v| numeric_line(v)))
                } else {
                    numeric_line(rest)
                }
            } else {
                line.strip_suffix(marker).and_then(numeric_line)
            };
            if let Some(n) = digits.and_then(candidate) {
                return Some(n);
            }
        }
    }
    None
}

/// Chooses agreeing image passes and excludes unrecognized readings from the confidence score.
pub fn select(bright: &Value, dim: &Value) -> Value {
    let passes = [bright, dim].map(|v| {
        let raw = text(&v["rawText"]).trim();
        (raw, parse_mmr(raw), number(&v["confidence"]).unwrap_or(0.0))
    });
    let raw = passes
        .iter()
        .map(|p| p.0)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let [(_, a, ca), (_, b, cb)] = passes;
    let (mmr, confidence) = match (a, b) {
        (Some(a), Some(b)) if a != b => (None, 0.0),
        (None, Some(_)) => (b, cb),
        (Some(_), None) => (a, ca),
        _ => (a.or(b), ca.max(cb)),
    };
    json!({"mmr":mmr,"rawText":raw,"confidence":confidence})
}

/// Checks whether a captured frame could belong to the main menu.
pub fn main_menu(gsi: &Value, process: &Value) -> bool {
    process["running"] == true
        && !truthy(&gsi["queueSearchSignal"])
        && !truthy(&gsi["inGameScreen"])
        && !contains_one(
            &text(&gsi["gameState"]).to_ascii_uppercase(),
            &[
                "HERO_SELECTION",
                "STRATEGY_TIME",
                "TEAM_SHOWCASE",
                "PRE_GAME",
                "GAME_IN_PROGRESS",
                "POST_GAME",
            ],
        )
        && !contains_one(
            &text(&gsi["playerActivity"]).to_ascii_lowercase(),
            &["play", "spectat"],
        )
}
