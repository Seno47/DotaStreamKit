//! Two-pass OCR of a user-selected Dota main-menu region, using packaged English and Russian models.
use crate::{App, Model, now, screen, store};
use dota_game_core::ocr;
use image::{DynamicImage, GrayImage, imageops::FilterType};
use serde_json::{Value, json};
use std::{fs, io, path::Path, time::Duration};
use tesseract_rs::{TessPageSegMode, TesseractAPI, get_embedded_tessdata};
fn problem(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}
fn prepare(dir: &Path) -> io::Result<TesseractAPI> {
    let models = dir.join("tesseract-native-v1");
    fs::create_dir_all(&models)?;
    for lang in ["eng", "rus"] {
        let data = get_embedded_tessdata(lang)
            .ok_or_else(|| problem(format!("Missing embedded OCR language {lang}")))?;
        let file = models.join(format!("{lang}.traineddata"));
        if fs::metadata(&file).map(|m| m.len()).ok() != Some(data.len() as u64) {
            store::atomic(&file, data)?;
        }
    }
    let api = TesseractAPI::new();
    api.init(
        models
            .to_str()
            .ok_or_else(|| problem("Invalid OCR data path"))?,
        "eng+rus",
    )
    .map_err(problem)?;
    api.set_page_seg_mode(TessPageSegMode::PSM_SINGLE_BLOCK)
        .map_err(problem)?;
    Ok(api)
}
fn grayscale(input: &DynamicImage, width: u32, height: u32) -> GrayImage {
    let mut img = input
        .resize_exact(
            (width * 3).max(60),
            (height * 3).max(30),
            FilterType::Lanczos3,
        )
        .into_luma8();
    let mut bins = [0usize; 256];
    for p in img.as_raw() {
        bins[usize::from(*p)] += 1;
    }
    let cutoff = (img.as_raw().len() / 100).max(1);
    let quant = |reverse: bool| {
        let mut count = 0;
        for i in 0..256 {
            let k = if reverse { 255 - i } else { i };
            count += bins[k];
            if count >= cutoff {
                return k as u8;
            }
        }
        0u8
    };
    let low = quant(false);
    let high = quant(true);
    if high > low {
        for p in img.as_mut() {
            *p = (((f64::from(*p) - f64::from(low)) * 255. / f64::from(high - low))
                .round()
                .clamp(0., 255.)) as u8;
        }
    }
    img
}
fn pass(api: &TesseractAPI, gray: &GrayImage, dim: bool) -> io::Result<Value> {
    let (gain, offset, threshold) = if dim {
        (1.9 * 2.2, -90., 55.)
    } else {
        (1.05 * 1.1, -10., 125.)
    };
    let bytes = gray
        .as_raw()
        .iter()
        .map(|v| {
            if f64::from(*v) * gain + offset >= threshold {
                255u8
            } else {
                0
            }
        })
        .collect::<Vec<_>>();
    api.set_image(
        &bytes,
        gray.width() as i32,
        gray.height() as i32,
        1,
        gray.width() as i32,
    )
    .map_err(problem)?;
    let text = api.get_utf8_text().map_err(problem)?;
    let confidence = api.mean_text_conf().map_err(problem)?;
    Ok(json!({"rawText":text.trim(),"confidence":confidence}))
}
fn read(api: &TesseractAPI, img: &DynamicImage, w: u32, h: u32) -> io::Result<Value> {
    let gray = grayscale(img, w, h);
    Ok(ocr::select(
        &pass(api, &gray, false)?,
        &pass(api, &gray, true)?,
    ))
}
fn target(m: &Model) -> Option<(Value, Value)> {
    let cfg = &m.config["protection"]["matchIntel"];
    let region = crate::region(&cfg["menuMmrOcrRegion"])?;
    if cfg["menuMmrOcrEnabled"] != true
        || !ocr::main_menu(
            &m.state["gsi"],
            &json!({"running":m.state["dota"]["processRunning"]}),
        )
    {
        return None;
    }
    let stats = &m.state["streamerStats"];
    let account = [&stats["streamerAccountId"], &stats["lastStreamerAccountId"]]
        .into_iter()
        .find(|v| !v.is_null() && **v != 0)
        .cloned()
        .or_else(|| {
            let a = cfg["streamerAccounts"].as_array()?;
            (a.len() == 1).then(|| a[0]["accountId"].clone())
        })
        .unwrap_or_default();
    Some((region, account))
}
fn apply_rating(model: &mut Model, account: &Value, mmr: u64) {
    let cfg = &mut model.config["protection"]["matchIntel"];
    let rows = cfg["streamerAccounts"].as_array();
    let index = rows.and_then(|rows| {
        rows.iter()
            .position(|row| {
                !account.is_null()
                    && dota_game_core::players::account(&row["accountId"])
                        == dota_game_core::players::account(account)
            })
            .or_else(|| (rows.len() == 1).then_some(0))
    });
    let field = match index {
        Some(i) => &mut cfg["streamerAccounts"][i]["mmr"],
        None => &mut cfg["streamerMmr"],
    };
    let previous = field.as_u64().unwrap_or(0);
    if previous != mmr {
        *field = json!(mmr);
        dota_game_core::stream_settings::normalize(cfg);
        model.event(
            "system",
            format!("Menu OCR MMR updated: from {previous} to {mmr}"),
        );
    }
}
fn record(model: &mut Model, account: &Value, result: io::Result<Value>) {
    match result {
        Ok(value) => {
            model.state["menuMmrOcr"] = json!({"lastRunAt":now(),"lastMmr":value["mmr"],"lastRawText":value["rawText"],"lastError":null});
            if let Some(mmr) = value["mmr"].as_u64() {
                apply_rating(model, account, mmr);
            }
        }
        Err(e) => {
            model.state["menuMmrOcr"]["lastRunAt"] = json!(now());
            model.state["menuMmrOcr"]["lastError"] = json!(e.to_string());
        }
    }
}
pub async fn run(app: App) {
    let mut worker = None;
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let m = app.model.lock().await;
        let Some((region, account)) = target(&m) else {
            continue;
        };
        let dir = m.dir.clone();
        drop(m);
        let rect = region.clone();
        let task = tokio::task::spawn_blocking(move || {
            let api = match worker {
                Some(w) => w,
                None => prepare(&dir)?,
            };
            let result = screen::capture(&rect).and_then(|img| {
                read(
                    &api,
                    &img,
                    rect["width"].as_u64().unwrap() as u32,
                    rect["height"].as_u64().unwrap() as u32,
                )
            });
            Ok::<_, io::Error>((api, result))
        })
        .await;
        let result = match task {
            Ok(Ok((api, result))) => {
                worker = Some(api);
                result
            }
            Ok(Err(e)) => {
                worker = None;
                Err(e)
            }
            Err(e) => {
                worker = None;
                Err(problem(e))
            }
        };
        let changed = app
            .change(|m| {
                if target(m).is_some_and(|(r, a)| r == region && a == account) {
                    record(m, &account, result);
                }
                Ok(())
            })
            .await;
        if let Err(e) = changed {
            eprintln!("Menu OCR: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_labeled_ratings_in_both_languages() {
        let dir = tempfile::tempdir().unwrap();
        let api = prepare(dir.path()).unwrap();
        for fixture in [
            include_bytes!("../tests/fixtures/rating-en.png").as_slice(),
            include_bytes!("../tests/fixtures/rating-ru.png").as_slice(),
        ] {
            let sample = image::load_from_memory(fixture).unwrap();
            let result = read(&api, &sample, sample.width(), sample.height()).unwrap();
            assert_eq!(result["mmr"], 4321, "{result}");
        }
    }
}
