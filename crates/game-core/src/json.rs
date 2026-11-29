//! Conversion at the boundary with older JSON configurations and GSI packets.
use serde_json::Value;

pub(crate) fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|v| v != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

pub(crate) fn display(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .map(|v| {
                if v.is_null() {
                    String::new()
                } else {
                    display(v)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
        _ => value.to_string(),
    }
}

pub(crate) fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(u8::from(*b).into()),
        Value::String(s) => {
            let s = s.trim();
            if s.is_empty() {
                return Some(0.0);
            }
            let prefix = s.get(..2).unwrap_or_default().to_ascii_lowercase();
            let radix = match prefix.as_str() {
                "0x" => 16,
                "0b" => 2,
                "0o" => 8,
                _ => 0,
            };
            if radix != 0 {
                return u64::from_str_radix(&s[2..], radix).ok().map(|n| n as f64);
            }
            s.parse::<f64>().ok().filter(|n| n.is_finite())
        }
        Value::Array(_) => number(&Value::String(display(value))),
        _ => None,
    }
}

pub(crate) fn metric(value: &Value) -> Option<f64> {
    if value.as_str() == Some("") {
        None
    } else {
        number(value)
    }
}

pub(crate) fn first<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .find_map(|key| v.get(key).filter(|v| !v.is_null()))
}

pub(crate) fn entries(v: &Value) -> Box<dyn Iterator<Item = (String, &Value)> + '_> {
    match v {
        Value::Object(map) => Box::new(map.iter().map(|(k, v)| (k.clone(), v))),
        Value::Array(a) => Box::new(a.iter().enumerate().map(|(i, v)| (i.to_string(), v))),
        _ => Box::new(std::iter::empty()),
    }
}

pub(crate) fn contains_one(s: &str, tests: &[&str]) -> bool {
    tests.iter().any(|test| s.contains(test))
}
