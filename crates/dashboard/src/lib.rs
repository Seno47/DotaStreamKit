//! Localized dashboard controls and settings helpers.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(target_arch = "wasm32")]
mod files;
#[cfg(target_arch = "wasm32")]
mod forms;
#[cfg(target_arch = "wasm32")]
mod goal;
#[cfg(target_arch = "wasm32")]
mod network;
#[cfg(target_arch = "wasm32")]
mod panel;
#[cfg(target_arch = "wasm32")]
mod prediction_cards;

#[cfg(any(target_arch = "wasm32", test))]
mod catalog {
    use serde_json::Value;
    use std::sync::LazyLock;
    static RU: LazyLock<Value> =
        LazyLock::new(|| serde_json::from_str(include_str!("ru.json")).expect("Russian catalog"));
    static EN: LazyLock<Value> =
        LazyLock::new(|| serde_json::from_str(include_str!("en.json")).expect("English catalog"));
    pub fn translate<'a>(lang: &str, key: &'a str) -> &'a str {
        let catalog = if lang == "en" { &EN } else { &RU };
        catalog[key]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| RU[key].as_str())
            .unwrap_or(key)
    }
    #[test]
    fn both_languages_cover_all_settings() {
        for key in RU.as_object().unwrap().keys() {
            assert!(EN[key].is_string(), "Missing English entry for {key}");
        }
        assert_eq!(translate("en", "variable.dire_hero_5"), "Dire hero slot 5");
    }
}
