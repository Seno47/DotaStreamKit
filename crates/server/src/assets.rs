//! PNG delivery and screenshot preparation for the OBS protection masks.
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, imageops::FilterType};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
};

const GENERATED: [&str; 6] = [
    "ward-eye-green.png",
    "sentry-eye-green.png",
    "minimap-wards.png",
    "fake-minimap-vision-realistic.png",
    "fake-minimap-vision-simple.png",
    "fake-minimap-vision-empty.png",
];
const SCREENSHOTS: [&str; 2] = ["draft-screenshot.png", "queue-screenshot.png"];
const SOURCE: [&str; 10] = [
    "ward-eye.png",
    "sentry-eye.png",
    "minimap-base-realistic.png",
    "minimap-base-simple.png",
    "rank-medal-calibration.png",
    "rank-immortal.png",
    "aegis.png",
    "roshan.png",
    "game1.png",
    "game2.png",
];
pub fn names() -> Vec<String> {
    let mut names: Vec<_> = SOURCE
        .into_iter()
        .chain(GENERATED)
        .chain(SCREENSHOTS)
        .map(String::from)
        .collect();
    names.extend((0..9).map(|n| format!("rank-medal-{n}.png")));
    names.extend((1..=5).map(|n| format!("rank-pip-{n}.png")));
    names.extend((0..10).map(|n| format!("topbar-slot-{n}.png")));
    names
}
pub fn status(dir: &Path) -> Value {
    let mut result = json!({});
    for name in names() {
        result[&name] = match fs::metadata(dir.join(&name)) {
            Ok(m) if m.is_file() => {
                json!({"exists":true,"bytes":m.len(),"kilobytes":(m.len()+512)/1024})
            }
            _ => json!({"exists":false,"bytes":0}),
        };
    }
    result
}
fn err(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}
fn png(img: &DynamicImage) -> io::Result<Vec<u8>> {
    let mut output = Cursor::new(Vec::new());
    img.write_to(&mut output, image::ImageFormat::Png)
        .map_err(err)?;
    Ok(output.into_inner())
}
fn decode(bytes: &[u8]) -> io::Result<DynamicImage> {
    let mut input = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    if !matches!(
        input.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP)
    ) {
        return Err(err("Upload a PNG, JPEG or WebP image"));
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(256 * 1024 * 1024);
    input.limits(limits);
    let mut decoder = input.into_decoder().map_err(err)?;
    let orientation = decoder.orientation().map_err(err)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(err)?;
    image.apply_orientation(orientation);
    Ok(image)
}
fn slots(img: &DynamicImage, config: &Value) -> io::Result<Vec<(String, Vec<u8>)>> {
    let mut result = Vec::new();
    for (n, slot) in config["protection"]["topBarSlots"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let field = |name: &str| {
            slot[name]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| err("Invalid top bar slot"))
        };
        let (x, y, w, h) = (
            field("left")?,
            field("top")?,
            field("width")?,
            field("height")?,
        );
        if x.checked_add(w).is_none_or(|v| v > img.width())
            || y.checked_add(h).is_none_or(|v| v > img.height())
            || w == 0
            || h == 0
        {
            return Err(err("Top bar slot outside screenshot"));
        }
        result.push((
            format!("topbar-slot-{n}.png"),
            png(&img.crop_imm(x, y, w, h))?,
        ));
    }
    Ok(result)
}
pub fn upload(dir: &Path, name: &str, url: &str, config: &Value) -> io::Result<()> {
    if !SCREENSHOTS.contains(&name) {
        return Err(err("Unknown screenshot name"));
    }
    let (prefix, data) = url
        .split_once(',')
        .ok_or_else(|| err("Invalid image data URL"))?;
    if ![
        "data:image/png;base64",
        "data:image/jpeg;base64",
        "data:image/webp;base64",
    ]
    .contains(&prefix.to_ascii_lowercase().as_str())
    {
        return Err(err("Upload a PNG, JPEG or WebP image"));
    }
    let bytes = STANDARD.decode(data).map_err(err)?;
    if bytes.len() > 30 * 1024 * 1024 {
        return Err(err("Image is too large"));
    }
    let image = decode(&bytes)?.resize_exact(1920, 1080, FilterType::Lanczos3);
    let mut prepared = if name == SCREENSHOTS[0] {
        slots(&image, config)?
    } else {
        vec![]
    };
    prepared.push((name.to_string(), png(&image)?));
    replace_set(dir, &prepared)
}
fn replace_set(dir: &Path, files: &[(String, Vec<u8>)]) -> io::Result<()> {
    let work = tempfile::tempdir_in(dir)?;
    let mut replaced = Vec::<(PathBuf, Option<PathBuf>)>::new();
    let result = (|| {
        for (name, bytes) in files {
            let prepared = work.path().join(name);
            fs::write(&prepared, bytes)?;
            let dest = dir.join(name);
            let backup = if dest.exists() {
                let old = work.path().join(format!("{name}.bak"));
                fs::rename(&dest, &old)?;
                Some(old)
            } else {
                None
            };
            replaced.push((dest.clone(), backup));
            fs::rename(prepared, dest)?;
        }
        Ok::<(), io::Error>(())
    })();
    if let Err(e) = result {
        for (dest, backup) in replaced.into_iter().rev() {
            let restore = (|| {
                if dest.exists() {
                    fs::remove_file(&dest)?;
                }
                if let Some(saved) = backup {
                    fs::rename(saved, dest)?;
                }
                Ok::<(), io::Error>(())
            })();
            if let Err(failure) = restore {
                return Err(io::Error::other(format!(
                    "Image rollback failed ({failure}). Files available at {}",
                    work.keep().display()
                )));
            }
        }
        return Err(e);
    }
    Ok(())
}
pub fn prepare(dir: &Path, defaults: &Path, config: &Value) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    for name in names()
        .into_iter()
        .filter(|n| !n.starts_with("topbar-slot-"))
    {
        if SCREENSHOTS.contains(&name.as_str()) && dir.join(&name).is_file() {
            continue;
        }
        let source = if GENERATED.contains(&name.as_str()) {
            defaults.join("generated").join(&name)
        } else {
            defaults.join(&name)
        };
        fs::copy(source, dir.join(name))?;
    }
    let screenshot = dir.join(SCREENSHOTS[0]);
    let image = fs::read(&screenshot)
        .and_then(|v| decode(&v))
        .and_then(|img| slots(&img, config));
    let tiles = match image {
        Ok(v) => v,
        Err(_) => {
            let original = fs::read(defaults.join(SCREENSHOTS[0]))?;
            let mut v = slots(&decode(&original)?, config)?;
            v.push((SCREENSHOTS[0].to_string(), original));
            v
        }
    };
    replace_set(dir, &tiles)
}
