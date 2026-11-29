//! Windows launcher for the portable and installed application.
#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod server;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match window::run() {
        Ok(code) => std::process::ExitCode::from(code),
        Err(error) => {
            native_windows_gui::error_message("DotaStreamKit", &error.to_string());
            std::process::ExitCode::FAILURE
        }
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("This launcher is used by the Windows distribution of DotaStreamKit.");
}
