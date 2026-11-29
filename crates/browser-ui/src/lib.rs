//! Presentation helpers shared by the OBS overlay and its dashboard preview.
#![forbid(unsafe_code)]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
pub mod goal;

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
