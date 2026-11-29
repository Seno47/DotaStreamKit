//! Menu-region capture and platform pickers. Only the configured rectangle is returned to the OCR engine.
use crate::{App, error, response};
use axum::{extract::State, http::StatusCode, response::Response};
use image::DynamicImage;
use serde_json::{Value, json};
use std::{io, path::Path};
use xcap::Monitor;
fn problem(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}
#[cfg(target_os = "linux")]
fn executable(name: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|dirs| std::env::split_paths(&dirs).any(|p| p.join(name).is_file()))
}
pub fn support() -> Value {
    #[cfg(windows)]
    {
        json!({"supported":true,"picker":"native","capture":"xcap","displayServer":"windows"})
    }
    #[cfg(target_os = "macos")]
    {
        json!({"supported":true,"picker":"manual","capture":"xcap","displayServer":"darwin"})
    }
    #[cfg(target_os = "linux")]
    {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland");
        if !wayland && std::env::var_os("DISPLAY").is_none() {
            return json!({"supported":false,"picker":"manual","capture":"none","displayServer":"x11","reason":"No display server detected (set DISPLAY or WAYLAND_DISPLAY)"});
        }
        let picker = if (wayland && executable("slurp")) || executable("slop") {
            "cli"
        } else {
            "manual"
        };
        json!({"supported":true,"picker":picker,"capture":if wayland&&executable("grim"){"grim"}else{"xcap"},"displayServer":if wayland{"wayland"}else{"x11"}})
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        json!({"supported":false,"picker":"manual","capture":"none","reason":"unsupported platform"})
    }
}
fn crop(v: &Value) -> io::Result<(i32, i32, u32, u32)> {
    let v = crate::region(v).ok_or_else(|| problem("Invalid screen region"))?;
    Ok((
        v["x"].as_i64().unwrap() as i32,
        v["y"].as_i64().unwrap() as i32,
        v["width"].as_u64().unwrap() as u32,
        v["height"].as_u64().unwrap() as u32,
    ))
}
/// Convert logical desktop coordinates to physical pixels relative to the monitor origin.
fn monitor_crop(
    rect: (i32, i32, u32, u32),
    origin: (i32, i32),
    scale: f64,
) -> io::Result<(u32, u32, u32, u32)> {
    let (x, y, w, h) = rect;
    let left = (f64::from(x - origin.0) * scale).round();
    let top = (f64::from(y - origin.1) * scale).round();
    if left < 0.0 || top < 0.0 {
        return Err(problem("Region crosses a monitor boundary"));
    }
    Ok((
        left as u32,
        top as u32,
        (f64::from(w) * scale).round().max(1.) as u32,
        (f64::from(h) * scale).round().max(1.) as u32,
    ))
}
pub fn capture(region: &Value) -> io::Result<DynamicImage> {
    let (x, y, w, h) = crop(region)?;
    let native = (|| {
        let monitor = Monitor::from_point(x + w as i32 / 2, y + h as i32 / 2).map_err(problem)?;
        let scale = f64::from(monitor.scale_factor().map_err(problem)?);
        let (lx, ly, width, height) = monitor_crop(
            (x, y, w, h),
            (monitor.x().map_err(problem)?, monitor.y().map_err(problem)?),
            scale,
        )?;
        let image = monitor
            .capture_region(lx, ly, width, height)
            .map_err(problem)?;
        Ok(DynamicImage::ImageRgba8(image))
    })();
    #[cfg(target_os = "linux")]
    if native.is_err() && executable("grim") {
        let result = std::process::Command::new("grim")
            .arg("-g")
            .arg(format!("{x},{y} {w}x{h}"))
            .arg("-")
            .output()?;
        if result.status.success() {
            return image::load_from_memory(&result.stdout).map_err(problem);
        }
    }
    native
}
#[cfg(windows)]
fn pick(_: &Path) -> io::Result<Option<Value>> {
    use std::{os::windows::process::CommandExt, process::Command};
    let result = Command::new(std::env::current_exe()?)
        .arg("--pick-region")
        .creation_flags(0x08000000)
        .output()?;
    if !result.status.success() {
        return Err(problem("Screen region picker failed"));
    }
    let v: Value = serde_json::from_slice(&result.stdout)?;
    Ok(crate::region(&v))
}
#[cfg(target_os = "linux")]
fn pick(_: &Path) -> io::Result<Option<Value>> {
    let wayland = support()["displayServer"] == "wayland";
    let grim = wayland && executable("slurp");
    let output = if grim {
        std::process::Command::new("slurp").output()?
    } else {
        std::process::Command::new("slop")
            .args(["-f", "%x,%y %wx%h"])
            .output()?
    };
    if !output.status.success() {
        return Ok(None);
    }
    Ok(picker_output(&String::from_utf8_lossy(&output.stdout)))
}
#[cfg(any(target_os = "linux", test))]
fn picker_output(raw: &str) -> Option<Value> {
    let (position, dimensions) = raw.trim().split_once(' ')?;
    let (x, y) = position.split_once(',')?;
    let (width, height) = dimensions.split_once('x')?;
    crate::region(&json!({"x":x,"y":y,"width":width,"height":height}))
}
#[cfg(not(any(windows, target_os = "linux")))]
fn pick(_: &Path) -> io::Result<Option<Value>> {
    Err(problem(
        "Interactive region picker is not available. Enter coordinates manually.",
    ))
}
pub async fn picker(State(app): State<App>) -> Response {
    if support()["picker"] == "manual" {
        return error(
            StatusCode::BAD_REQUEST,
            "Interactive region picker is not available. Enter coordinates manually.",
        );
    }
    let Ok(_lock) = app.picker.try_lock() else {
        return error(StatusCode::CONFLICT, "Region picker is already open");
    };
    let root = app.public.parent().unwrap_or(&app.public).to_owned();
    match tokio::task::spawn_blocking(move || pick(&root)).await {
        Ok(Ok(Some(region))) => {
            match app
                .change(|m| {
                    m.config["protection"]["matchIntel"]["menuMmrOcrRegion"] = region.clone();
                    Ok(())
                })
                .await
            {
                Ok(()) => response(json!({"region":region})),
                Err(e) => error(e.0, &e.1),
            }
        }
        Ok(Ok(None)) => response(json!({"cancelled":true})),
        Ok(Err(e)) => error(StatusCode::BAD_REQUEST, &e.to_string()),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Region picker failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_accepts_negative_origins_and_checks_size() {
        for (x, y, width, height) in [
            (100, 200, 120, 30),
            (0, 0, 1920, 1080),
            (-1920, -200, 120, 30),
        ] {
            let rect = json!({"x":x,"y":y,"width":width,"height":height});
            assert_eq!(
                picker_output(&format!("{x},{y} {width}x{height}")),
                Some(rect.clone())
            );
            assert_eq!(crop(&rect).unwrap(), (x, y, width, height));
        }
        for invalid in ["", "invalid", "10,20 5x30", "1,2 10x", "1,2 -30x30"] {
            assert_eq!(picker_output(invalid), None);
        }
    }
    #[test]
    fn monitor_crop_converts_dpi_and_checks_monitor_origin() {
        assert_eq!(
            monitor_crop((120, 70, 40, 20), (100, 50), 2.).unwrap(),
            (40, 40, 80, 40)
        );
        assert!(monitor_crop((20, 70, 40, 20), (100, 50), 2.).is_err());
    }
}
