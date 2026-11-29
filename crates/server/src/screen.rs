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
pub fn capture(region: &Value) -> io::Result<DynamicImage> {
    let (x, y, w, h) = crop(region)?;
    let native = (|| {
        let monitor = Monitor::from_point(x + w as i32 / 2, y + h as i32 / 2).map_err(problem)?;
        let scale = f64::from(monitor.scale_factor().map_err(problem)?);
        let lx = (f64::from(x - monitor.x().map_err(problem)?) * scale).round();
        let ly = (f64::from(y - monitor.y().map_err(problem)?) * scale).round();
        if lx < 0. || ly < 0. {
            return Err(problem("Region crosses a monitor boundary"));
        }
        let w = (f64::from(w) * scale).round().max(1.) as u32;
        let h = (f64::from(h) * scale).round().max(1.) as u32;
        let image = monitor
            .capture_region(lx as u32, ly as u32, w, h)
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
fn pick(root: &Path) -> io::Result<Option<Value>> {
    use std::{fs, os::windows::process::CommandExt, process::Command};
    let temp = tempfile::tempdir()?;
    let out = temp.path().join("region.json");
    let script = root.join("scripts/pick-screen-region.ps1");
    let ps = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| problem("Missing Windows system directory"))?
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let run = Command::new(ps)
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .arg("-ResultFile")
        .arg(&out)
        .creation_flags(0x08000000)
        .output()?;
    if !run.status.success() {
        return Err(problem("Region picker failed"));
    }
    let raw = fs::read_to_string(out)
        .unwrap_or_else(|_| String::from_utf8_lossy(&run.stdout).into_owned());
    let raw = raw.trim_start_matches('\u{feff}').trim();
    if raw.is_empty() || raw == "null" {
        return Ok(None);
    }
    let region: Value = serde_json::from_str(raw)?;
    Ok(crate::region(&region))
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
    let raw = String::from_utf8_lossy(&output.stdout);
    let Some((pos, dim)) = raw.trim().split_once(' ') else {
        return Ok(None);
    };
    let (Some((x, y)), Some((w, h))) = (pos.split_once(','), dim.split_once('x')) else {
        return Ok(None);
    };
    Ok(crate::region(&json!({"x":x,"y":y,"width":w,"height":h})))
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
