//! Windows portable release installer invoked by the dashboard during self-update.
#![forbid(unsafe_code)]
#[cfg(any(windows, test))]
mod install;

#[cfg(windows)]
mod windows {
    use crate::install;
    use std::{
        env,
        ffi::{OsStr, OsString},
        fs,
        io::{self, ErrorKind},
        os::windows::process::CommandExt,
        path::{Path, PathBuf},
        process::Command,
        thread,
        time::{Duration, Instant},
    };

    fn argument<'a>(args: &'a [OsString], key: &str) -> Option<&'a OsStr> {
        args.windows(2)
            .find(|a| a[0].eq_ignore_ascii_case(key))
            .map(|a| a[1].as_os_str())
    }
    fn invalid(message: &str) -> io::Error {
        io::Error::new(ErrorKind::InvalidInput, message)
    }
    fn protected(root: &Path) -> bool {
        let root = root
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_lowercase();
        ["ProgramFiles", "ProgramFiles(x86)"]
            .into_iter()
            .filter_map(env::var_os)
            .any(|v| Path::new(&root).starts_with(v.to_string_lossy().to_lowercase()))
    }

    fn wait_pid(pid: u32) -> io::Result<()> {
        if pid == 0 {
            return Ok(());
        }
        let start = Instant::now();
        loop {
            let output = Command::new("tasklist.exe")
                .args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {pid}")])
                .creation_flags(0x08000000)
                .output()?;
            if !output.status.success() {
                return Err(io::Error::other(
                    "Could not check the running DotaStreamKit process",
                ));
            }
            let needle = format!("\",\"{pid}\",\"");
            if !String::from_utf8_lossy(&output.stdout).contains(&needle) {
                return Ok(());
            }
            if start.elapsed() > Duration::from_secs(30) {
                return Err(io::Error::new(
                    ErrorKind::TimedOut,
                    "DotaStreamKit is still running",
                ));
            }
            thread::sleep(Duration::from_millis(250));
        }
    }

    fn download(url: &str, archive: &Path) -> io::Result<()> {
        let pair = url
            .strip_prefix("https://github.com/Seno47/DotaStreamKit/releases/download/")
            .and_then(|path| path.split_once('/'));
        let valid = pair.is_some_and(|(tag, file)| {
            let version = tag.strip_prefix('v').unwrap_or(tag);
            !version.is_empty()
                && version
                    .split('.')
                    .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
                && file == format!("DotaStreamKit-{version}-win-x64.zip")
        });
        if !valid {
            return Err(invalid(
                "Expected a published DotaStreamKit Windows release asset",
            ));
        }
        let system_directory = PathBuf::from(
            env::var_os("SystemRoot").ok_or_else(|| invalid("Missing Windows directory"))?,
        )
        .join("System32");
        let result = Command::new(system_directory.join("curl.exe"))
            .args(["-q", "--globoff"])
            .args([
                "--fail",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-time",
                "180",
                "--output",
            ])
            .arg(archive)
            .arg(url)
            .status()?;
        if result.success() {
            Ok(())
        } else {
            Err(io::Error::other("Could not download the Windows release"))
        }
    }

    pub fn update() -> io::Result<()> {
        let args: Vec<_> = env::args_os().skip(1).collect();
        let app = PathBuf::from(
            argument(&args, "--app-root").ok_or_else(|| invalid("Missing --app-root"))?,
        )
        .canonicalize()?;
        let root = app
            .parent()
            .ok_or_else(|| invalid("Missing installation root"))?;
        if app
            .file_name()
            .is_none_or(|n| !n.eq_ignore_ascii_case("app"))
            || !root.join("DotaStreamKit.exe").is_file()
        {
            return Err(invalid("Expected a DotaStreamKit installation"));
        }
        let exe = env::current_exe()?.canonicalize()?;
        let elevated = is_elevated::is_elevated();
        if protected(root) && !elevated {
            let status = runas::Command::new(root.join("DotaStreamKitUpdater.exe"))
                .args(&args)
                .status()?;
            return if status.success() {
                Ok(())
            } else {
                Err(io::Error::other(
                    "Administrator permission is required to install this update",
                ))
            };
        }
        if exe.parent() == Some(root) {
            // Keep the running updater outside the directory it is about to replace.
            let mut builder = tempfile::Builder::new();
            builder.prefix("DotaStreamKit-updater-run-");
            let temp = if elevated {
                builder.tempdir_in(root)?
            } else {
                builder.tempdir()?
            };
            let runner = temp.path().join("DotaStreamKitUpdater.exe");
            fs::copy(exe, &runner)?;
            Command::new(runner)
                .args(&args)
                .arg("--relocated")
                .arg("1")
                .spawn()?;
            let _ = temp.keep();
            return Ok(());
        }
        let version = argument(&args, "--version")
            .unwrap_or_default()
            .to_string_lossy();
        println!("Updating DotaStreamKit to {version}");
        let mut builder = tempfile::Builder::new();
        builder.prefix("DotaStreamKit-update-");
        let temp = if elevated {
            builder.tempdir_in(root)?
        } else {
            builder.tempdir()?
        };
        let archive = temp.path().join("release.zip");
        let supplied = argument(&args, "--archive-path")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        if let Some(source) = supplied.as_ref().filter(|_| !elevated) {
            fs::copy(source, &archive)?;
        } else {
            let url = argument(&args, "--download-url")
                .and_then(OsStr::to_str)
                .ok_or_else(|| invalid("Missing update archive or URL"))?;
            download(url, &archive)?;
        }
        let unpack = temp.path().join("extract");
        fs::create_dir(&unpack)?;
        let release = install::stage(&archive, &unpack)?;
        for key in ["--pid", "--launcher-pid"] {
            if let Some(pid) = argument(&args, key)
                .and_then(OsStr::to_str)
                .and_then(|s| s.parse().ok())
            {
                wait_pid(pid)?;
            }
        }
        install::install(&release, root)?;
        if !elevated
            && argument(&args, "--delete-archive") == Some(OsStr::new("1"))
            && let Some(source) = supplied
        {
            let _ = fs::remove_file(&source);
            if let Some(parent) = source.parent().filter(|p| {
                p.file_name()
                    .is_some_and(|s| s.to_string_lossy().starts_with("DotaStreamKit-update-"))
            }) {
                let _ = fs::remove_dir(parent);
            }
        }
        if elevated {
            let windows = PathBuf::from(
                env::var_os("SystemRoot").ok_or_else(|| invalid("Missing Windows directory"))?,
            );
            Command::new(windows.join("explorer.exe"))
                .arg(root.join("DotaStreamKit.exe"))
                .spawn()?;
        } else {
            Command::new(root.join("DotaStreamKit.exe"))
                .current_dir(root)
                .spawn()?;
        }
        Ok(())
    }
}
#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match windows::update() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Update failed: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("The automatic update installer is part of the Windows distribution.");
}
