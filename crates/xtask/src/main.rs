//! Rebuild the distributable browser modules and the bindings used by the replay tests.
#![forbid(unsafe_code)]
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

fn run(command: &mut Command) -> io::Result<()> {
    let status = command.status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{command:?} exited with {status}"
        )))
    }
}
fn bindings(root: &Path, name: &str, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    let module = name.replace('-', "_") + ".wasm";
    run(Command::new("wasm-bindgen")
        .args(["--target", "web", "--no-typescript", "--out-dir"])
        .arg(destination)
        .arg(
            root.join("target/wasm32-unknown-unknown/release")
                .join(module),
        ))
}
fn main() -> io::Result<()> {
    if env::args().nth(1).as_deref() != Some("wasm") {
        return Err(io::Error::other(
            "Usage: cargo run --locked -p xtask -- wasm",
        ));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap();
    let cargo_home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|p| p.join(".cargo")))
        .ok_or_else(|| io::Error::other("Cargo home directory unavailable"))?;
    let existing = env::var("CARGO_ENCODED_RUSTFLAGS").ok();
    let mut flags: Vec<String> = match existing {
        Some(s) => s
            .split('\x1f')
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
        None => env::var("RUSTFLAGS")
            .unwrap_or_default()
            .split_whitespace()
            .map(String::from)
            .collect(),
    };
    for (path, replacement) in [(&cargo_home as &Path, "/cargo"), (root, "/workspace")] {
        flags.push("--remap-path-prefix".into());
        flags.push(format!("{}={replacement}", path.display()));
    }
    let build = |packages: &[&str]| {
        run(
            Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
                .current_dir(root)
                .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
                .args([
                    "build",
                    "--locked",
                    "--release",
                    "--target",
                    "wasm32-unknown-unknown",
                    "--target-dir",
                    "target",
                    "--lib",
                ])
                .args(packages),
        )
    };
    // The replay interface enables bindings which are unnecessary in the two browser binaries.
    build(&["-p", "dota-game-core", "--features", "js-api"])?;
    bindings(
        root,
        "dota-game-core",
        &root.join("scripts/rust-fixtures/wasm"),
    )?;
    build(&["-p", "dota-dashboard", "-p", "dota-overlay"])?;
    for name in ["dota-dashboard", "dota-overlay"] {
        bindings(root, name, &root.join("public/wasm"))?;
    }
    Ok(())
}
