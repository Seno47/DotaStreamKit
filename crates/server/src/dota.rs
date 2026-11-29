//! Steam library discovery and installation of the versioned GSI configuration.
use crate::store;
use serde_json::{Value, json};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

pub struct Target {
    path: PathBuf,
    cfg: PathBuf,
    source: String,
}
impl Target {
    pub fn describe(&self) -> Value {
        json!({"dotaPath":self.path,"cfgDir":self.cfg,"source":self.source})
    }
    pub fn bind(&self, config: &mut Value) {
        config["dota"]["installPath"] = json!(self.path);
        config["dota"]["cfgDir"] = json!(self.cfg);
        config["dota"]["detectionSource"] = json!(self.source);
    }
    pub fn install(&self, token: &str, port: u16) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.cfg)?;
        let path = self.cfg.join("gamestate_integration_dotastreamkit.cfg");
        write_gsi(&path, token, port)?;
        Ok(path)
    }
}
fn write_gsi(path: &Path, token: &str, port: u16) -> io::Result<()> {
    let contents = include_str!("dota-gsi.cfg")
        .replace("{port}", &port.to_string())
        .replace("{token}", token);
    if fs::read(path).ok().as_deref() != Some(contents.as_bytes()) {
        store::atomic(path, contents.as_bytes())?;
    }
    Ok(())
}

pub fn refresh_installed(config: &Value, port: u16) -> io::Result<()> {
    let Some(dir) = config["dota"]["cfgDir"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
    else {
        return Ok(());
    };
    let Some(token) = config["dota"]["gsiToken"]
        .as_str()
        .filter(|s| !s.is_empty())
    else {
        return Ok(());
    };
    let path = Path::new(dir).join("gamestate_integration_dotastreamkit.cfg");
    if path.is_file() {
        write_gsi(&path, token, port)?;
    }
    Ok(())
}

fn resolve(p: &Path, source: &str) -> Option<Target> {
    let candidates = [
        (p.to_owned(), p.join("game/dota/cfg/gamestate_integration")),
        (
            p.ancestors().nth(2).unwrap_or(p).to_owned(),
            p.join("cfg/gamestate_integration"),
        ),
        (p.ancestors().nth(4).unwrap_or(p).to_owned(), p.to_owned()),
    ];
    for (path, cfg) in candidates {
        if path.join("game/dota").is_dir() || path.join("game/bin").is_dir() {
            return Some(Target {
                path,
                cfg,
                source: source.to_owned(),
            });
        }
    }
    if p.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("gamestate_integration"))
    {
        return Some(Target {
            path: p.ancestors().nth(4)?.to_owned(),
            cfg: p.to_owned(),
            source: source.to_owned(),
        });
    }
    None
}
pub fn manual(input: &str) -> Option<Target> {
    let input = input.trim().trim_matches('"');
    if input.is_empty() {
        return None;
    }
    let absolute = std::path::absolute(input).ok()?;
    resolve(&absolute, "manual")
}

fn roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut found = Vec::new();
        for (key, field) in [
            (r"HKCU\Software\Valve\Steam", "SteamPath"),
            (r"HKCU\Software\Valve\Steam", "SteamExe"),
            (r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
            (r"HKLM\SOFTWARE\Valve\Steam", "InstallPath"),
        ] {
            let Some(sys) = env::var_os("SystemRoot") else {
                continue;
            };
            let Ok(out) = Command::new(Path::new(&sys).join("System32/reg.exe"))
                .args(["query", key, "/v", field])
                .creation_flags(0x08000000)
                .output()
            else {
                continue;
            };
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if let Some((_, value)) = line.split_once("REG_SZ") {
                    let path = PathBuf::from(value.trim());
                    found.push(if field == "SteamExe" {
                        path.parent().unwrap_or(&path).to_owned()
                    } else {
                        path
                    });
                }
            }
        }
        for key in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(p) = env::var_os(key) {
                found.push(PathBuf::from(p).join("Steam"));
            }
        }
        found.extend([
            PathBuf::from(r"C:\SteamLibrary"),
            PathBuf::from(r"D:\SteamLibrary"),
        ]);
        found
    }
    #[cfg(not(windows))]
    {
        let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
            return vec![];
        };
        if cfg!(target_os = "macos") {
            return vec![home.join("Library/Application Support/Steam")];
        }
        [
            ".steam/steam",
            ".steam/debian-installation",
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ]
        .iter()
        .map(|p| home.join(p))
        .collect()
    }
}
pub fn detect() -> Option<Target> {
    let mut dirs = Vec::new();
    for root in roots() {
        if !dirs.contains(&root) {
            dirs.push(root.clone());
        }
        if let Ok(vdf) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            let fields: Vec<_> = vdf.split('"').collect();
            for slice in fields.windows(3) {
                if slice[0] == "path" && slice[1].trim().is_empty() {
                    let path = PathBuf::from(slice[2].replace(r"\\", r"\"));
                    if !dirs.contains(&path) {
                        dirs.push(path);
                    }
                }
            }
        }
    }
    dirs.into_iter().find_map(|root| {
        resolve(
            &root.join("steamapps/common/dota 2 beta"),
            &format!("Steam library: {}", root.display()),
        )
    })
}
pub fn running() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let Some(sys) = env::var_os("SystemRoot") else {
            return false;
        };
        Command::new(Path::new(&sys).join("System32/tasklist.exe"))
            .args(["/FI", "IMAGENAME eq dota2.exe", "/NH"])
            .creation_flags(0x08000000)
            .output()
            .is_ok_and(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .to_ascii_lowercase()
                    .contains("dota2.exe")
            })
    }
    #[cfg(not(windows))]
    {
        Command::new("pgrep")
            .args(["-x", "dota2"])
            .output()
            .is_ok_and(|out| out.status.success())
    }
}

#[cfg(test)]
mod refresh_tests {
    use super::*;
    #[test]
    fn existing_installation_follows_port_and_token_change() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = json!({"dota":{"cfgDir":tmp.path(),"gsiToken":"fixture"}});
        let f = tmp.path().join("gamestate_integration_dotastreamkit.cfg");
        refresh_installed(&cfg, 2999).unwrap();
        assert!(!f.exists());
        fs::write(&f, "old").unwrap();
        refresh_installed(&cfg, 2999).unwrap();
        let s = fs::read_to_string(f).unwrap();
        assert!(s.contains(":2999/gsi/dota2") && s.contains("fixture"));
    }
}
