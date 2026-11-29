//! Normalizes persisted streamer settings from earlier application versions.
use crate::{
    json::{display, first, number, text, truthy},
    stats::{integer, positive, string},
};
use serde_json::{Value, json};

fn cp1251(c: char) -> Option<u8> {
    const EXT: &str =
        "ЂЃ‚ѓ„…†‡€‰Љ‹ЊЌЋЏђ‘’“”•–—\u{0098}™љ›њќћџ ЎўЈ¤Ґ¦§Ё©Є«¬\u{00ad}®Ї°±Ііґµ¶·ё№є»јЅѕї";
    if c.is_ascii() {
        return Some(c as u8);
    }
    if let Some(i) = EXT.chars().position(|x| x == c) {
        return Some(0x80 + i as u8);
    }
    let n = c as u32;
    if (0x410..=0x44f).contains(&n) {
        return Some((n - 0x410 + 0xc0) as u8);
    }
    u8::try_from(n).ok()
}

fn score(s: &str) -> usize {
    let mut cost = 0;
    let chars: Vec<_> = s.chars().collect();
    for c in &chars {
        cost += match *c {
            '\u{fffd}' => 100,
            '\0'..='\u{0008}'
            | '\u{000b}'
            | '\u{000c}'
            | '\u{000e}'..='\u{001f}'
            | '\u{007f}'..='\u{009f}' => 30,
            _ => 0,
        };
    }
    for latin in [true, false] {
        let mut it = chars.iter().copied().peekable();
        while let Some(c) = it.next() {
            let matched = if latin {
                "ÃÂÐÑ".contains(c)
                    && it
                        .peek()
                        .is_some_and(|s| ('\u{0080}'..='\u{00bf}').contains(s))
            } else {
                "РС".contains(c)
                    && it.peek().is_some_and(|s| {
                        ('\u{00a0}'..='\u{00bf}').contains(s)
                            || ('\u{0400}'..='\u{045f}').contains(s)
                    })
            };
            if matched {
                it.next();
                cost += 12;
            }
        }
    }
    cost
}

/// Repairs persisted UTF-8 names interpreted as Latin-1 or Windows-1251.
pub fn repair(s: &str) -> String {
    let mut best = s.trim().to_string();
    let latin = best
        .chars()
        .map(|c| u8::try_from(c as u32).ok())
        .collect::<Option<Vec<_>>>();
    let cyrillic = best.chars().map(cp1251).collect::<Option<Vec<_>>>();
    let mut cost = score(&best);
    for bytes in [latin, cyrillic].into_iter().flatten() {
        let c = String::from_utf8_lossy(&bytes);
        let c = c.trim();
        let next = score(c);
        if !c.is_empty() && next < cost {
            best = c.to_owned();
            cost = next;
        }
    }
    best
}

fn accounts(value: &Value, fallback: i64) -> Value {
    let mut rows: Vec<(u64, Value)> = Vec::new();
    for row in value.as_array().into_iter().flatten() {
        let Some(id) = first(row, &["accountId", "dotaId", "id"])
            .and_then(positive)
            .filter(|n| *n > 0)
        else {
            continue;
        };
        let mmr = match row.get("mmr") {
            Some(v) if !v.is_null() && v != "" => integer(Some(v), 0, 99999, 0),
            _ => fallback,
        };
        let goal = integer(first(row, &["goalMmr", "targetMmr"]), 0, 99999, 0);
        let start = integer(first(row, &["goalStartMmr", "goalBaseMmr"]), 0, 99999, 0);
        let name = if truthy(&row["label"]) {
            &row["label"]
        } else {
            &row["name"]
        };
        let item = json!({"accountId":id,"label":repair(text(name)).chars().take(40).collect::<String>(),"mmr":mmr,"goalMmr":goal,
            "goalStartMmr":if start==mmr{0}else{start},"boundAt":string(&row["boundAt"])});
        if let Some((_, v)) = rows.iter_mut().find(|(n, _)| *n == id) {
            *v = item;
        } else {
            rows.push((id, item));
        }
    }
    json!(
        rows.into_iter()
            .map(|(_, v)| v)
            .take(20)
            .collect::<Vec<_>>()
    )
}

fn region(v: &Value) -> Value {
    if !v.is_object() {
        return Value::Null;
    }
    let mut out = json!({});
    for (k, min, max) in [
        ("x", -10000, 10000),
        ("y", -10000, 10000),
        ("width", 10, 2000),
        ("height", 10, 2000),
    ] {
        let Some(n) = v
            .get(k)
            .and_then(|v| if v.is_null() { Some(0.0) } else { number(v) })
        else {
            return Value::Null;
        };
        out[k] = json!((n.trunc() as i64).clamp(min, max));
    }
    out
}

/// Applies display defaults while retaining unrelated settings in the supplied JSON.
pub fn normalize(s: &mut Value) {
    for k in [
        "showStreamerStats",
        "showStreamerMmrGoalStart",
        "menuMmrOcrEnabled",
    ] {
        s[k] = json!(s[k] == true);
    }
    for k in [
        "showStreamerRankMedal",
        "showStreamerMmr",
        "showStreamerWinLoss",
        "hideStreamerStatsDuringDraft",
        "showStreamerMmrGoal",
        "showStreamerMmrGoalInMenu",
        "showStreamerMmrGoalDuringDraft",
        "showStreamerMmrGoalInGame",
        "showStreamerMmrGoalProgress",
        "showStreamerMmrGoalCurrent",
        "showStreamerMmrGoalTarget",
        "showStreamerMmrGoalRecord",
        "showStreamerMmrGoalWinRate",
        "showStreamerMmrGoalEta",
        "showStreamerMmrGoalDelta",
        "showStreamerMmrGoalBackground",
        "streamerMmrGoalAnimated",
        "autoUpdateStreamerMmr",
    ] {
        s[k] = json!(s[k] != false);
    }
    for k in [
        "streamerWinLossPosition",
        "streamerWinLossMenuPosition",
        "streamerWinLossGamePosition",
    ] {
        if !matches!(text(&s[k]), "left" | "right" | "top" | "bottom") {
            s[k] = if k == "streamerWinLossPosition" {
                json!("left")
            } else {
                s["streamerWinLossPosition"].clone()
            };
        }
    }
    if ![
        "classic",
        "bubbles",
        "neon",
        "minimal",
        "lightning",
        "eye",
        "scanner",
        "shimmer",
        "comet",
        "aurora",
        "pulse",
        "segments",
        "liquid",
        "equalizer",
        "heartbeat",
        "sparks",
        "glitch",
    ]
    .contains(&text(&s["streamerMmrGoalTemplate"]))
    {
        s["streamerMmrGoalTemplate"] = json!("classic");
    }
    for (k, default) in [
        ("FillStart", "#63c9ff"),
        ("FillEnd", "#8df0a1"),
        ("Track", "#101720"),
        ("Accent", "#ffdf91"),
        ("Text", "#f8f1df"),
    ] {
        let key = format!("streamerMmrGoal{k}");
        let c = text(&s[&key]).trim();
        s[key] = json!(if c.len() == 7
            && c.starts_with('#')
            && c.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            c.to_ascii_lowercase()
        } else {
            default.into()
        });
    }
    for (k, min, max, default) in [
        ("streamerMmrGoalBarHeight", 8, 64, 13),
        ("streamerMmrGoalBarRadius", 0, 40, 7),
        ("streamerMmrGoalGlow", 0, 30, 12),
        ("streamerMmrGoalPaddingTop", 0, 48, 10),
        ("streamerMmrGoalPaddingRight", 0, 48, 10),
        ("streamerMmrGoalPaddingBottom", 0, 48, 10),
        ("streamerMmrGoalPaddingLeft", 0, 48, 10),
        ("streamerMmr", 0, 99999, 0),
        ("streamerGoalMmr", 0, 99999, 0),
        ("streamerGoalStartMmr", 0, 99999, 0),
        ("streamerMmrWinDelta", 0, 200, 25),
        ("streamerMmrLossDelta", 0, 200, 25),
    ] {
        s[k] = json!(integer(s.get(k), min, max, default));
    }
    let speed = s
        .get("streamerMmrGoalAnimationSpeed")
        .and_then(|v| if v.is_null() { Some(0.0) } else { number(v) });
    s["streamerMmrGoalAnimationSpeed"] = json!(speed.map_or(1.0, |n| n.clamp(0.25, 3.0)));
    for (suffix, default) in [
        ("StartPrefix", ""),
        ("StartSuffix", " → "),
        ("CurrentPrefix", ""),
        ("CurrentSuffix", ""),
        ("TargetPrefix", "/ "),
        ("TargetSuffix", ""),
        ("DeltaPrefix", "+"),
        ("DeltaSuffix", ""),
    ] {
        let k = format!("streamerMmrGoal{suffix}");
        s[&k] = json!(
            if s[&k].is_null() {
                default.into()
            } else {
                display(&s[&k])
            }
            .chars()
            .take(24)
            .collect::<String>()
        );
    }
    s["streamerMmrGoalCustomCss"] = json!(
        text(&s["streamerMmrGoalCustomCss"])
            .chars()
            .take(8000)
            .collect::<String>()
    );
    s["menuMmrOcrRegion"] = region(&s["menuMmrOcrRegion"]);
    s["autoBindStreamerAccounts"] = json!(true);
    if !matches!(text(&s["streamerMedalSource"]), "auto" | "account" | "mmr") {
        s["streamerMedalSource"] = json!("auto");
    }
    s["streamerAccounts"] = accounts(
        &s["streamerAccounts"],
        s["streamerMmr"].as_i64().unwrap_or_default(),
    );
}
