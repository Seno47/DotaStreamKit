use dota_game_core::{ocr, prediction};
use proptest::prelude::*;
use serde_json::json;

proptest! {
    #[test]
    fn late_packet_cannot_prove_early_success(target in 0..1000, extra in 0..1000, deadline in 1..3600) {
        let meta = json!({"type":"last_hits_by_minute","target":target,"deadlineSeconds":deadline});
        let gsi = json!({"lastHits":target+extra,"clockTime":deadline+1});
        prop_assert_eq!(prediction::result(&meta,&gsi,""), None);
    }
    #[test]
    fn labeled_mmr_roundtrips(mmr in 1u32..100000) {
        prop_assert_eq!(ocr::parse_mmr(&format!("Рейтинг: {mmr}")),Some(mmr));
        prop_assert_eq!(ocr::parse_mmr(&mmr.to_string()),None);
    }
}
