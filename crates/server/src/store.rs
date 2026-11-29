//! Compatible JSON files, atomic replacements, backup recovery and mutual exclusion with older releases.
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::NamedTempFile;

pub fn merge(target: &mut Value, patch: &Value) {
    let Some(map) = patch.as_object() else {
        return;
    };
    if !target.is_object() {
        *target = json!({});
    }
    for (key, value) in map {
        if matches!(key.as_str(), "__proto__" | "constructor" | "prototype") {
            continue;
        }
        if value.is_object() {
            merge(&mut target[key], value);
        } else {
            target[key] = value.clone();
        }
    }
}
pub fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(
        path.parent()
            .ok_or_else(|| io::Error::other("Missing data directory"))?,
    )?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
fn suffix(path: &Path, tail: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(tail);
    name.into()
}
fn read_valid(path: &Path) -> io::Result<Option<(Vec<u8>, Value)>> {
    match fs::read(path) {
        Ok(bytes) => {
            let obj = serde_json::from_slice(&bytes).ok();
            Ok(obj.map(|v| (bytes, v)))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn load(path: &Path, defaults: &Value) -> io::Result<Value> {
    let mut value = defaults.clone();
    if let Some((_, saved)) = read_valid(path)? {
        merge(&mut value, &saved);
        return Ok(value);
    }
    if path.is_file() {
        fs::copy(
            path,
            suffix(
                path,
                &format!(".corrupt-{}", chrono::Utc::now().timestamp_micros()),
            ),
        )?;
    }
    if let Some((bytes, backup)) = read_valid(&suffix(path, ".bak"))? {
        merge(&mut value, &backup);
        atomic(path, &bytes)?;
    } else {
        atomic(path, &serde_json::to_vec_pretty(&value)?)?;
    }
    Ok(value)
}
pub fn save(path: &Path, value: &Value) -> io::Result<()> {
    if let Some((bytes, _)) = read_valid(path)? {
        atomic(&suffix(path, ".bak"), &bytes)?;
    }
    atomic(path, &serde_json::to_vec_pretty(value)?)
}

fn alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // PID is parsed as u32 and is passed as an argument without invoking a shell.
        Command::new("tasklist.exe")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .creation_flags(0x08000000)
            .output()
            .map(|r| {
                String::from_utf8_lossy(&r.stdout)
                    .lines()
                    .any(|line| line.split("\",\"").nth(1) == Some(pid.to_string().as_str()))
            })
            .unwrap_or(true)
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "linux")]
        if Path::new("/proc/self").is_dir() {
            return match fs::metadata(format!("/proc/{pid}")) {
                Ok(_) => true,
                Err(e) => e.kind() != io::ErrorKind::NotFound,
            };
        }
        Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "pid="])
            .output()
            .map(|r| String::from_utf8_lossy(&r.stdout).trim() == pid.to_string())
            .unwrap_or(true)
    }
}
pub struct Instance {
    path: PathBuf,
    identity: Vec<u8>,
    _gate: File,
}
impl Instance {
    pub fn acquire(dir: &Path, port: u16) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        let gate = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join(".native.lock"))?;
        gate.try_lock()
            .map_err(|_| io::Error::other("DotaStreamKit is already running"))?;
        let path = dir.join(".instance.lock");
        let identity = serde_json::to_vec(
            &json!({"pid":std::process::id(),"port":port,"startedAt":super::now(),"nativeGate":true}),
        )?;
        let mut fresh = NamedTempFile::new_in(dir)?;
        fresh.write_all(&identity)?;
        fresh.as_file().sync_all()?;
        match fresh.persist_noclobber(&path) {
            Ok(_) => {}
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
                let bytes = fs::read(&path)?;
                let record = serde_json::from_slice::<Value>(&bytes).unwrap_or_default();
                let owner = record["pid"].as_u64().and_then(|n| u32::try_from(n).ok());
                // Older Node versions create an empty file immediately before writing the owner.
                let just_created = fs::metadata(&path)?
                    .modified()?
                    .elapsed()
                    .is_ok_and(|age| age.as_secs() < 5);
                // Native instances hold the OS lock for their entire lifetime, including crashes.
                // Legacy hosts only use the PID file, so verify their process before reclaiming it.
                if record["nativeGate"] != true
                    && (owner.is_some_and(alive) || (owner.is_none() && just_created))
                {
                    return Err(io::Error::other("DotaStreamKit is already running"));
                }
                fs::remove_file(&path)?;
                e.file.persist_noclobber(&path).map_err(|err| err.error)?;
            }
            Err(e) => return Err(e.error),
        }
        Ok(Self {
            path,
            identity,
            _gate: gate,
        })
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        if fs::read(&self.path).is_ok_and(|v| v == self.identity) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_lock_recovers_after_a_crash_but_preserves_live_legacy_instances() {
        let dir = tempfile::tempdir().unwrap();
        let lock = Instance::acquire(dir.path(), 37273).unwrap();
        let record = fs::read(dir.path().join(".instance.lock")).unwrap();
        assert!(Instance::acquire(dir.path(), 37274).is_err());
        drop(lock);
        fs::write(dir.path().join(".instance.lock"), record).unwrap();
        drop(Instance::acquire(dir.path(), 37273).unwrap());
        fs::write(
            dir.path().join(".instance.lock"),
            json!({"pid":std::process::id()}).to_string(),
        )
        .unwrap();
        assert!(Instance::acquire(dir.path(), 37273).is_err());
    }
    #[test]
    fn merge_filters_reserved_keys() {
        let mut settings = json!({"safe":{"existing":true}});
        merge(
            &mut settings,
            &json!({"__proto__":{"forbidden":true},"constructor":{"prototype":{}},"safe":{"prototype":{"nested":true},"value":42}}),
        );
        assert_eq!(settings, json!({"safe":{"existing":true,"value":42}}));
        let mut nested = json!({});
        merge(
            &mut nested,
            &json!({"a":{"b":{"__proto__":{"forbidden":true},"ok":1}},"list":[1,2,3]}),
        );
        assert_eq!(nested, json!({"a":{"b":{"ok":1}},"list":[1,2,3]}));
    }
}
