//! Stages the published archive before replacing installed files. Each replaced file has a rollback copy.
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};
use zip::ZipArchive;

fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
fn normal_member(s: &str) -> io::Result<PathBuf> {
    let mut path = PathBuf::new();
    for part in s.trim_end_matches(['/', '\\']).split(['/', '\\']) {
        if part.is_empty()
            || part.contains(':')
            || part.ends_with([' ', '.'])
            || !matches!(
                Path::new(part).components().collect::<Vec<_>>().as_slice(),
                [Component::Normal(_)]
            )
        {
            return Err(invalid("Invalid path in release archive"));
        }
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        if matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit())
        {
            return Err(invalid("Reserved filename in release archive"));
        }
        path.push(part);
    }
    Ok(path)
}

pub fn stage(path: &Path, stage: &Path) -> io::Result<PathBuf> {
    let mut zip = ZipArchive::new(File::open(path)?)?;
    let mut remaining = 4u64 * 1024 * 1024 * 1024;
    if zip.len() > 150_000 {
        return Err(invalid("Release has too many files"));
    }
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        let rel = normal_member(&entry.name()?)?;
        let out = stage.join(rel);
        if entry.is_symlink() {
            return Err(invalid("Unexpected symbolic link in Windows release"));
        }
        if entry.is_dir() {
            fs::create_dir_all(&out)?;
            continue;
        }
        let bytes = entry.size();
        remaining = remaining
            .checked_sub(bytes)
            .ok_or_else(|| invalid("Release is too large"))?;
        fs::create_dir_all(
            out.parent()
                .ok_or_else(|| invalid("Invalid file location"))?,
        )?;
        let mut file = File::create_new(out)?;
        if io::copy(&mut entry.take(bytes + 1), &mut file)? != bytes {
            return Err(invalid("Invalid release member size"));
        }
        file.flush()?;
    }
    let looks_like_release = |p: &Path| {
        p.join("app").is_dir()
            && p.join("runtime").is_dir()
            && p.join("DotaStreamKit.exe").is_file()
    };
    if looks_like_release(stage) {
        return Ok(stage.into());
    }
    let mut roots = Vec::new();
    for child in fs::read_dir(stage)? {
        let child = child?;
        if child
            .file_name()
            .to_string_lossy()
            .starts_with("DotaStreamKit-")
            && looks_like_release(&child.path())
        {
            roots.push(child.path());
        }
    }
    if roots.len() != 1 {
        return Err(invalid("Expected one DotaStreamKit release in the archive"));
    }
    Ok(roots.remove(0))
}

fn regular(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(m) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if m.file_attributes() & 0x400 != 0 {
                    return Err(invalid("Install tree contains a reparse point"));
                }
            }
            if m.is_symlink() {
                return Err(invalid("Install tree contains a symbolic link"));
            }
            Ok(Some(m))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn files(root: &Path, rel: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    // app/data belongs to the portable user across upgrades.
    if rel
        .to_string_lossy()
        .replace('\\', "/")
        .eq_ignore_ascii_case("app/data")
    {
        return Ok(());
    }
    let path = root.join(rel);
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            files(root, &rel.join(entry?.file_name()), out)?;
        }
    } else if path.is_file() {
        out.push(rel.into());
    }
    Ok(())
}

fn make_parents(root: &Path, p: &Path) -> io::Result<()> {
    let mut dir = root.to_path_buf();
    for component in p.components() {
        dir.push(component.as_os_str());
        match regular(&dir)? {
            Some(m) if m.is_dir() => {}
            Some(_) => return Err(invalid("Expected an installation directory")),
            None => fs::create_dir(&dir)?,
        }
    }
    Ok(())
}

pub fn install(source: &Path, root: &Path) -> io::Result<()> {
    let mut members = Vec::new();
    for rel in [
        "app",
        "runtime",
        "DotaStreamKit.exe",
        "DotaStreamKitUpdater.exe",
    ] {
        files(source, Path::new(rel), &mut members)?;
    }
    let backups = tempfile::Builder::new()
        .prefix(".dsk-rollback-")
        .tempdir_in(root)?;
    let mut changes = Vec::<(PathBuf, Option<PathBuf>)>::new();
    let result = (|| {
        for (i, rel) in members.iter().enumerate() {
            let parent = rel.parent().ok_or_else(|| invalid("Invalid destination"))?;
            make_parents(root, parent)?;
            let dest = root.join(rel);
            let mut fresh = tempfile::NamedTempFile::new_in(root.join(parent))?;
            io::copy(&mut File::open(source.join(rel))?, fresh.as_file_mut())?;
            fresh.as_file().sync_all()?;
            let backup = match regular(&dest)? {
                Some(m) if m.is_file() => {
                    let saved = backups.path().join(i.to_string());
                    fs::rename(&dest, &saved)?;
                    Some(saved)
                }
                Some(_) => return Err(invalid("Expected a regular destination file")),
                None => None,
            };
            changes.push((dest.clone(), backup));
            fresh.persist(&dest)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        for (dest, saved) in changes.into_iter().rev() {
            let restored = (|| {
                if dest.is_file() {
                    fs::remove_file(&dest)?;
                }
                if let Some(old) = saved {
                    fs::rename(old, dest)?;
                }
                Ok::<_, io::Error>(())
            })();
            if let Err(failure) = restored {
                return Err(io::Error::other(format!(
                    "Update failed ({e}). Rollback failed ({failure}). Backups: {}",
                    backups.keep().display()
                )));
            }
        }
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restores_program_files_and_preserves_portable_data() {
        let old = tempfile::tempdir().unwrap();
        let new = tempfile::tempdir().unwrap();
        for root in [old.path(), new.path()] {
            fs::create_dir_all(root.join("app/data")).unwrap();
            fs::create_dir(root.join("runtime")).unwrap();
        }
        fs::write(old.path().join("app/server"), b"old").unwrap();
        fs::write(new.path().join("app/server"), b"new").unwrap();
        fs::write(old.path().join("app/data/state.json"), b"user").unwrap();
        fs::write(new.path().join("app/data/state.json"), b"release").unwrap();
        fs::create_dir(old.path().join("runtime/node")).unwrap();
        fs::write(new.path().join("runtime/node"), b"new").unwrap();
        assert!(install(new.path(), old.path()).is_err());
        assert_eq!(fs::read(old.path().join("app/server")).unwrap(), b"old");
        fs::remove_dir(old.path().join("runtime/node")).unwrap();
        install(new.path(), old.path()).unwrap();
        assert_eq!(fs::read(old.path().join("app/server")).unwrap(), b"new");
        assert_eq!(
            fs::read(old.path().join("app/data/state.json")).unwrap(),
            b"user"
        );
    }
}
