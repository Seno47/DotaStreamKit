//! Discover published GitHub releases and hand them to the packaged platform updater.
use crate::{App, error, now, response};
use axum::{extract::State, http::StatusCode, response::Response};
use reqwest::Client;
use serde_json::{Value, json};
use std::{
    cmp::Ordering,
    env, fs,
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};
use tokio::sync::Mutex;
const LATEST: &str = "https://api.github.com/repos/Seno47/DotaStreamKit/releases/latest";
const DOWNLOAD: &str = "https://github.com/Seno47/DotaStreamKit/releases/download/";
pub struct Updates {
    client: Client,
    installing: Mutex<bool>,
}
impl Updates {
    pub fn new() -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: Client::builder()
                .https_only(true)
                .user_agent(concat!("DotaStreamKit/", env!("CARGO_PKG_VERSION")))
                .timeout(Duration::from_secs(15))
                .build()?,
            installing: Mutex::new(false),
        })
    }
}
fn version(v: &str) -> &str {
    v.trim().strip_prefix(['v', 'V']).unwrap_or(v.trim())
}
fn compare(a: &str, b: &str) -> Ordering {
    let nums = |v: &str| {
        version(v)
            .split(['.', '-'])
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    let (a, b) = (nums(a), nums(b));
    (0..a.len().max(b.len()))
        .map(|n| a.get(n).unwrap_or(&0).cmp(b.get(n).unwrap_or(&0)))
        .find(|o| !o.is_eq())
        .unwrap_or(Ordering::Equal)
}
fn platform(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    [
        ("win-x64", ".zip", "win32-x64"),
        ("linux-x64", ".tar.gz", "linux-x64"),
        ("darwin-arm64", ".tar.gz", "darwin-arm64"),
        ("darwin-x64", ".tar.gz", "darwin-x64"),
    ]
    .into_iter()
    .find(|(key, ext, _)| n.contains(key) && n.ends_with(ext))
    .map(|(_, _, p)| p)
}
fn current() -> String {
    format!(
        "{}-{}",
        match env::consts::OS {
            "windows" => "win32",
            "macos" => "darwin",
            s => s,
        },
        match env::consts::ARCH {
            "x86_64" => "x64",
            "aarch64" => "arm64",
            s => s,
        }
    )
}
fn release(doc: &Value) -> Value {
    let latest = version(
        doc["tag_name"]
            .as_str()
            .or(doc["name"].as_str())
            .unwrap_or(""),
    );
    let assets: Vec<_> = doc["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let name = a["name"].as_str()?;
            let url = a["browser_download_url"]
                .as_str()
                .filter(|s| !s.is_empty())?;
            Some(json!({"name":name,"size":a["size"],"url":url,"platform":platform(name)?}))
        })
        .collect();
    let current = env!("CARGO_PKG_VERSION");
    json!({"currentVersion":current,"latestVersion":latest,"updateAvailable":doc["draft"]!=true&&doc["prerelease"]!=true&&compare(latest,current).is_gt(),"releaseOnly":true,"draft":doc["draft"]==true,"prerelease":doc["prerelease"]==true,"releaseUrl":doc["html_url"].as_str().unwrap_or(""),"publishedAt":doc["published_at"],"notes":doc["body"].as_str().unwrap_or("").chars().take(8000).collect::<String>(),"assets":assets})
}
async fn fetch(client: &Client, api: &str) -> io::Result<Value> {
    let mut res = client
        .get(api)
        .header("accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(io::Error::other)?
        .error_for_status()
        .map_err(io::Error::other)?;
    let mut bytes = vec![];
    while let Some(chunk) = res.chunk().await.map_err(io::Error::other)? {
        if bytes.len() + chunk.len() > 2 * 1024 * 1024 {
            return Err(io::Error::other("Release metadata is too large"));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(release(&serde_json::from_slice(&bytes)?))
}
async fn check(app: &App) -> io::Result<Value> {
    let result = fetch(&app.updates.client, LATEST).await;
    app.change(|m| {
        let u = &mut m.state["update"];
        u["checking"] = json!(false);
        u["checkedAt"] = json!(now());
        match &result {
            Ok(v) => {
                u["error"] = json!("");
                for k in [
                    "currentVersion",
                    "latestVersion",
                    "updateAvailable",
                    "releaseUrl",
                ] {
                    u[k] = v[k].clone();
                }
            }
            Err(e) => u["error"] = json!(e.to_string()),
        }
        Ok(())
    })
    .await
    .map_err(io::Error::other)?;
    result
}
pub async fn check_api(State(app): State<App>) -> Response {
    match check(&app).await {
        Ok(v) => response(v),
        Err(e) => error(StatusCode::BAD_GATEWAY, &e.to_string()),
    }
}
fn official_release_asset<'a>(asset: &'a Value, v: &str) -> io::Result<(&'a str, String)> {
    let name = asset["name"].as_str().unwrap_or("");
    let url = asset["url"].as_str().unwrap_or("");
    if v.is_empty()
        || !v
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        || name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
    {
        return Err(io::Error::other(
            "Expected an official DotaStreamKit release asset",
        ));
    }
    let download_url = [
        format!("{DOWNLOAD}v{v}/{name}"),
        format!("{DOWNLOAD}{v}/{name}"),
    ]
    .into_iter()
    .find(|expected| expected == url)
    .ok_or_else(|| io::Error::other("Expected an official DotaStreamKit release asset"))?;
    Ok((name, download_url))
}
async fn start(app: &App, status: &Value) -> io::Result<Value> {
    if status["updateAvailable"] != true {
        return Ok(json!({"ok":true,"message":"Already up to date","status":status}));
    }
    let mut started = app.updates.installing.lock().await;
    if *started {
        return Ok(
            json!({"ok":true,"message":"Update is already running. DotaStreamKit will restart when the update is installed.","status":status}),
        );
    }
    let p = current();
    let asset = status["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["platform"] == p)
        .ok_or_else(|| io::Error::other("No update asset is available for this platform"))?;
    let version = status["latestVersion"].as_str().unwrap_or("");
    let (name, url) = official_release_asset(asset, version)?;
    let root = app
        .public
        .parent()
        .ok_or_else(|| io::Error::other("Missing application root"))?;
    let executable = if cfg!(windows) {
        "DotaStreamKitUpdater.exe"
    } else {
        "DotaStreamKitUpdater"
    };
    let bin = [root.parent().unwrap_or(root), root]
        .into_iter()
        .map(|p| p.join(executable))
        .find(|p| p.is_file())
        .ok_or_else(|| io::Error::other("Updater is not available in this build"))?;
    let max = 500u64 * 1024 * 1024;
    if asset["size"].as_u64().is_some_and(|v| v > max) {
        return Err(io::Error::other("Update archive is too large"));
    }
    let temp = tempfile::Builder::new()
        .prefix("DotaStreamKit-update-")
        .tempdir()?;
    let archive = temp.path().join(name);
    let mut file = fs::File::create(&archive)?;
    let mut res = app
        .updates
        .client
        .get(&url)
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(io::Error::other)?
        .error_for_status()
        .map_err(io::Error::other)?;
    let mut received = 0;
    while let Some(chunk) = res.chunk().await.map_err(io::Error::other)? {
        received += chunk.len() as u64;
        if received > max {
            return Err(io::Error::other("Update archive is too large"));
        }
        file.write_all(&chunk)?;
    }
    if received == 0 || asset["size"].as_u64().is_some_and(|n| n != received) {
        return Err(io::Error::other("Incomplete update archive"));
    }
    file.sync_all()?;
    drop(file);
    let mut cmd = Command::new(bin);
    cmd.arg("--app-root")
        .arg(root)
        .arg("--download-url")
        .arg(url)
        .arg("--archive-path")
        .arg(&archive)
        .args([
            "--delete-archive",
            "1",
            "--version",
            version,
            "--asset-name",
            name,
            "--pid",
            &std::process::id().to_string(),
        ]);
    if let Some(pid) = env::var("DOTASTREAMKIT_LAUNCHER_PID")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|n| *n > 0)
    {
        cmd.arg("--launcher-pid").arg(pid.to_string());
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let _ = temp.keep();
    *started = true;
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        std::process::exit(47)
    });
    Ok(
        json!({"ok":true,"message":"Update started. DotaStreamKit will restart when the update is installed.","status":status}),
    )
}
pub async fn install(State(app): State<App>, req: axum::extract::Request) -> Response {
    let Ok(body) = axum::body::to_bytes(req.into_body(), 2 * 1024 * 1024).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "Request body is too large");
    };
    if !body.is_empty() && serde_json::from_slice::<Value>(&body).is_err() {
        return error(StatusCode::BAD_REQUEST, "Invalid JSON body");
    }

    match check(&app).await {
        Err(e) => error(StatusCode::BAD_GATEWAY, &e.to_string()),
        Ok(status) => match start(&app, &status).await {
            Ok(v) => response(v),
            Err(e) => error(StatusCode::BAD_REQUEST, &e.to_string()),
        },
    }
}
pub async fn startup(app: App) {
    if env::var("DOTASTREAMKIT_SKIP_UPDATE_CHECK").as_deref() == Ok("1") {
        return;
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    if let Ok(status) = check(&app).await
        && cfg!(windows)
        && app.model.lock().await.config["updates"]["autoInstall"] == true
        && app
            .public
            .parent()
            .and_then(Path::parent)
            .is_some_and(|p| p.join("DotaStreamKitUpdater.exe").is_file())
        && let Err(e) = start(&app, &status).await
    {
        eprintln!("Startup update: {e}");
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn update_transport_requires_https() {
        let updates = Updates::new().unwrap();
        let error = updates
            .client
            .get("http://127.0.0.1:1/")
            .send()
            .await
            .unwrap_err();
        assert!(
            error.is_builder(),
            "expected rejection before connecting: {error}"
        );
    }

    #[test]
    fn filters_releases_and_checks_downloads_before_installing() {
        let doc = json!({"tag_name":"v9.0.0","assets":[{"name":"DotaStreamKit-9.0.0-win-x64.zip","browser_download_url":"https://github.com/Seno47/DotaStreamKit/releases/download/v9.0.0/DotaStreamKit-9.0.0-win-x64.zip"}]});
        let status = release(&doc);
        assert_eq!(status["updateAvailable"], true);
        let asset = &status["assets"][0];
        let (name, url) = official_release_asset(asset, "9.0.0").unwrap();
        assert_eq!(name, "DotaStreamKit-9.0.0-win-x64.zip");
        assert_eq!(url, asset["url"].as_str().unwrap());
        let mut unprefixed = asset.clone();
        unprefixed["url"] = json!(format!("{DOWNLOAD}9.0.0/{name}"));
        assert_eq!(
            official_release_asset(&unprefixed, "9.0.0").unwrap().1,
            unprefixed["url"]
        );
        let mut invalid = status["assets"][0].clone();
        invalid["url"] = json!("https://example.org/archive");
        assert!(official_release_asset(&invalid, "9.0.0").is_err());
        let mut beta = doc;
        beta["prerelease"] = json!(true);
        assert_eq!(release(&beta)["updateAvailable"], false);
    }
}
