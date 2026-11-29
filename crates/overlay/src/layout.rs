//! Dota HUD coordinates use a configurable reference canvas and bottom-anchored minimaps.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub vertical: f64,
    pub width: f64,
    pub height: f64,
    pub bottom: bool,
}

pub fn number(v: Option<&Value>, fallback: f64) -> f64 {
    let n = match v {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::Null) => Some(0.0),
        Some(Value::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
        Some(Value::String(s)) if s.trim().is_empty() => Some(0.0),
        Some(Value::String(s)) => s.trim().parse().ok(),
        _ => None,
    };
    n.filter(|n| n.is_finite()).unwrap_or(fallback)
}
fn bounded(v: Option<&Value>, max: f64, fallback: f64) -> f64 {
    let value = number(v, f64::NAN);
    if value.is_nan() {
        fallback
    } else {
        value.max(0.0).min(max)
    }
}
impl Rect {
    pub fn top(left: f64, top: f64, width: f64, height: f64) -> Self {
        Self {
            left,
            vertical: top,
            width,
            height,
            bottom: false,
        }
    }
    pub fn from_json(v: &Value) -> Self {
        let bottom = v.get("bottom").is_some();
        Self {
            left: number(v.get("left"), 0.0),
            vertical: number(v.get(if bottom { "bottom" } else { "top" }), 0.0),
            width: number(v.get("width"), 0.0),
            height: number(v.get("height"), 0.0),
            bottom,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Reference {
    pub width: f64,
    pub height: f64,
}
impl Reference {
    pub fn new(cfg: &Value) -> Self {
        let width = number(cfg.get("width"), 0.0);
        let height = number(cfg.get("height"), 0.0);
        if width > 0.0 && height > 0.0 {
            Self { width, height }
        } else {
            Self {
                width: 1920.0,
                height: 1080.0,
            }
        }
    }
    pub fn queue(self, cfg: &Value) -> Vec<Rect> {
        let (w, h) = (self.width, self.height);
        if cfg["queueMode"] == "full" {
            return vec![Rect::top(0.0, 0.0, w, h)];
        }
        let profile = bounded(cfg.get("queueProfileRight"), w, 398.0);
        let chat = &cfg["queueChatBox"];
        let x = bounded(chat.get("left"), w, 616.0);
        let y = bounded(chat.get("top"), h, 742.0);
        let cw = bounded(chat.get("width"), w - x, 688.0);
        let ch = bounded(chat.get("height"), h - y, 317.0);
        let right = x + cw;
        let bottom = y + ch;
        [
            Rect::top(profile, 0.0, w - profile, y),
            Rect::top(profile, y, (x - profile).max(0.0), ch),
            Rect::top(right, y, w - right, ch),
            Rect::top(profile, bottom, w - profile, h - bottom),
        ]
        .into_iter()
        .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
        .collect()
    }
}

pub fn mask_slot(index: usize, mode: &str, team: &str) -> bool {
    if mode != "streamer_team" {
        return true;
    }
    match team.to_ascii_lowercase().as_str() {
        "radiant" => index < 5,
        "dire" => index >= 5,
        _ => true,
    }
}
pub fn minimap_source<'a>(cfg: &'a Value, key: &str) -> Option<&'a Value> {
    let size = cfg["minimapSize"].as_str().unwrap_or("normal");
    cfg[key]
        .get(size)
        .filter(|v| !v.is_null())
        .or_else(|| cfg[key].get("normal").filter(|v| !v.is_null()))
}
pub fn label_box(reference: Reference, cfg: &Value) -> Rect {
    let large = cfg["minimapSize"] == "large";
    let raw = minimap_source(cfg, "minimapBoxes").unwrap_or(&cfg["minimapBox"]);
    let left = bounded(raw.get("left"), reference.width, 0.0);
    let fallback_h = if large { 326.0 } else { 280.0 };
    let width = number(raw.get("width"), if large { 326.0 } else { 272.0 })
        .max(1.0)
        .min(reference.width - left);
    let height = number(raw.get("height"), fallback_h)
        .max(1.0)
        .min(reference.height);
    let top = bounded(
        raw.get("top"),
        reference.height - height,
        reference.height - fallback_h,
    );
    let bottom = number(raw.get("bottom"), reference.height - top - height)
        .max(0.0)
        .min(reference.height - height);
    Rect {
        left,
        vertical: (bottom + height - 43.0)
            .max(0.0)
            .min(reference.height - 34.0),
        width: width.max(330.0),
        height: 34.0,
        bottom: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn queue_cutouts_and_team_masks() {
        let reference = Reference::new(&Value::Null);
        let segments = reference.queue(&Value::Null);
        assert_eq!(segments[0], Rect::top(398.0, 0.0, 1522.0, 742.0));
        assert_eq!(segments[3], Rect::top(398.0, 1059.0, 1522.0, 21.0));
        assert_eq!(
            reference.queue(&json!({"queueMode":"full"})),
            [Rect::top(0.0, 0.0, 1920.0, 1080.0)]
        );
        assert!(!mask_slot(4, "streamer_team", "DIRE"));
        assert!(mask_slot(5, "streamer_team", "dire"));
        assert!(mask_slot(4, "streamer_team", "unknown"));
        assert_eq!(label_box(reference, &Value::Null).vertical, 237.0);
    }
}
