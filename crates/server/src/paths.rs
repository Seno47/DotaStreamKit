//! Application paths for repository runs, portable archives and installed launchers.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

pub fn root() -> io::Result<PathBuf> {
    if let Some(dir) = env::var_os("DOTASTREAMKIT_APP_ROOT") {
        return Ok(dir.into());
    }
    let executable = env::current_exe()?;
    if let Some(dir) = executable.parent() {
        for root in [dir.join("app"), dir.parent().unwrap_or(dir).join("app")] {
            if root.join("public/index.html").is_file() {
                return Ok(root);
            }
        }
    }
    env::current_dir()
}
pub fn data(root: &Path, preview: bool) -> PathBuf {
    env::var_os("DOTASTREAMKIT_DATA_DIR")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            root.join(if preview {
                "output/native-preview"
            } else {
                "data"
            })
        })
}

fn copy_missing(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = match fs::symlink_metadata(src) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if meta.is_symlink() {
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_missing(&entry.path(), &dst.join(entry.file_name()))?;
        }
    } else if meta.is_file() && !dst.exists() {
        let parent = dst
            .parent()
            .ok_or_else(|| io::Error::other("Missing data directory"))?;
        let mut staged = tempfile::NamedTempFile::new_in(parent)?;
        io::copy(&mut fs::File::open(src)?, staged.as_file_mut())?;
        staged.as_file().sync_all()?;
        if let Err(e) = staged.persist_noclobber(dst)
            && e.error.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e.error);
        }
    }
    Ok(())
}
pub fn import_previous(root: &Path, dir: &Path) -> io::Result<()> {
    let previous = root.join("data");
    if !previous.is_dir() || previous.canonicalize()? == dir.canonicalize()? {
        return Ok(());
    }
    for name in ["config.json", "state.json", "twitch-token.json", "assets"] {
        copy_missing(&previous.join(name), &dir.join(name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrating_installed_data_preserves_newer_destination_files() {
        let root = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("data/assets")).unwrap();
        fs::write(root.path().join("data/config.json"), "old").unwrap();
        fs::write(root.path().join("data/assets/test.png"), "source").unwrap();
        fs::write(dir.path().join("config.json"), "new").unwrap();
        import_previous(root.path(), dir.path()).unwrap();
        assert_eq!(fs::read(dir.path().join("config.json")).unwrap(), b"new");
        assert_eq!(
            fs::read(dir.path().join("assets/test.png")).unwrap(),
            b"source"
        );
    }
}
