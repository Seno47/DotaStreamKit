//! Grouped writes for settings, statistics and imported assets. An interrupted batch rolls back on startup.
use crate::store;
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

const PENDING: &str = ".pending-write";
fn local(name: &str) -> io::Result<&Path> {
    let path = Path::new(name);
    if path.as_os_str().is_empty() || !path.components().all(|p| matches!(p, Component::Normal(_)))
    {
        return Err(io::Error::other("Invalid transaction path"));
    }
    let valid = matches!(
        name,
        "config.json"
            | "state.json"
            | "config.json.bak"
            | "state.json.bak"
            | "twitch-token.json"
            | "twitch-token.json.bak"
    ) || (path.parent() == Some(Path::new("assets"))
        && path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| crate::assets::names().iter().any(|item| item == s)));
    if !valid {
        return Err(io::Error::other("Unexpected transaction path"));
    }
    Ok(path)
}
fn retire(dir: &Path, pending: &Path) -> io::Result<()> {
    let garbage = tempfile::tempdir_in(dir)?;
    fs::rename(pending, garbage.path().join("finished"))?;
    Ok(())
}
fn undo(dir: &Path, pending: &Path) -> io::Result<()> {
    let entries: Vec<(String, bool)> =
        serde_json::from_slice(&fs::read(pending.join("files.json"))?)?;
    for (i, (name, existed)) in entries.into_iter().enumerate().rev() {
        let target = dir.join(local(&name)?);
        if existed {
            store::atomic(&target, &fs::read(pending.join(i.to_string()))?)?;
        } else {
            match fs::remove_file(&target) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                other => other?,
            }
        }
    }
    retire(dir, pending)
}
pub fn recover(dir: &Path) -> io::Result<()> {
    let pending = dir.join(PENDING);
    if pending.exists() {
        undo(dir, &pending)?;
    }
    Ok(())
}
pub type Writes = Vec<(String, Vec<u8>)>;
pub fn json_file(dir: &Path, writes: &mut Writes, name: &str, value: &Value) -> io::Result<()> {
    let file = dir.join(local(name)?);
    match fs::read(file) {
        Ok(bytes) if serde_json::from_slice::<Value>(&bytes).is_ok() => {
            writes.push((format!("{name}.bak"), bytes))
        }
        Ok(_) => (),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    writes.push((name.to_string(), serde_json::to_vec_pretty(value)?));
    Ok(())
}
pub fn commit(dir: &Path, writes: Writes) -> io::Result<()> {
    if writes.is_empty() {
        return Ok(());
    }
    recover(dir)?;
    let work = tempfile::tempdir_in(dir)?;
    let mut entries = Vec::new();
    for (i, (name, _)) in writes.iter().enumerate() {
        let target = dir.join(local(name)?);
        let existed = match fs::read(target) {
            Ok(bytes) => {
                store::atomic(&work.path().join(i.to_string()), &bytes)?;
                true
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };
        entries.push(json!([name, existed]));
    }
    store::atomic(
        &work.path().join("files.json"),
        &serde_json::to_vec(&entries)?,
    )?;
    let pending: PathBuf = dir.join(PENDING);
    fs::rename(work.path(), &pending)?;
    let result = writes
        .iter()
        .try_for_each(|(name, bytes)| store::atomic(&dir.join(local(name)?), bytes))
        .and_then(|_| retire(dir, &pending));
    if let Err(e) = result {
        undo(dir, &pending).map_err(|restore| {
            io::Error::other(format!(
                "Data write failed ({e}); recovery pending ({restore})"
            ))
        })?;
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restores_interrupted_group_before_loading_state() {
        let dir = tempfile::tempdir().unwrap();
        let pending = dir.path().join(PENDING);
        fs::create_dir(&pending).unwrap();
        fs::write(
            pending.join("files.json"),
            br#"[["config.json",true],["state.json",false]]"#,
        )
        .unwrap();
        fs::write(pending.join("0"), b"original").unwrap();
        fs::write(dir.path().join("config.json"), b"replacement").unwrap();
        fs::write(dir.path().join("state.json"), b"created").unwrap();
        recover(dir.path()).unwrap();
        recover(dir.path()).unwrap();
        assert_eq!(
            fs::read(dir.path().join("config.json")).unwrap(),
            b"original"
        );
        assert!(!dir.path().join("state.json").exists());
    }
}
