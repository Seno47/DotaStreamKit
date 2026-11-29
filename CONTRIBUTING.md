# Contributing to DotaStreamKit

Thanks for taking the time to improve DotaStreamKit.

This project is a local tool for Dota 2 streamers. Changes should keep that use case in mind: reliable GSI handling, predictable OBS overlays, safe Twitch prediction automation, and clear setup for people who are not developers.

## Before You Start

- Search existing issues and pull requests first.
- Open an issue before large changes, UI redesigns, new integrations, or behavior that affects Twitch predictions.
- Do not include Twitch tokens, client secrets, local `data/` files, OBS credentials, or private screenshots.
- Security reports should follow `SECURITY.md`, not public issues.

## Development Setup

Requirements:

- Node.js 20.9 or newer for asset and test tooling
- npm
- PowerShell for the bundled Windows helper scripts
- Stable Rust, CMake and a C++ compiler. On Windows install the Visual Studio Desktop development with C++ workload including CMake. On Linux install the development packages for XCB, Xrandr, DBus, PipeWire, Wayland, EGL, GBM and Clang.

Start the local app from the checkout.

```powershell
cargo run --locked -p dota-server
```

Dashboard:

```text
http://localhost:37273
```

OBS overlay:

```text
http://localhost:37273/overlay.html
```

## Rust development

The control panel and OBS overlay compile from Rust to WebAssembly. The replay tests also build WebAssembly bindings for the shared game rules. The Windows release also builds its launcher and updater from the Cargo workspace. A checkout includes the WebAssembly modules needed for `npm start`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo run --locked -p xtask -- wasm
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run test:rust-parity
```

Start the native server from a checkout with `cargo run --locked -p dota-server` or `npm start`. It listens on port 37273 and reads `data/`. For isolated testing use `cargo run --locked -p dota-server -- --preview` on port 37274 with `output/native-preview/`. Both accept `PORT` and `DOTASTREAMKIT_DATA_DIR`. The native server includes English and Russian OCR models and uses system screen capture. A first build needs network access for Tesseract, Leptonica and language data. Windows archives contain the Rust launcher, updater and server. Build Linux and macOS archives on the matching architecture with the corresponding release script under PowerShell 7.

Install the test dependencies with `npm ci`. The HTTP contract tests use the native debug binary by default. On Windows run the following commands.

```powershell
cargo build --locked -p dota-server
$env:DOTASTREAMKIT_TEST_SERVER_BIN = (Resolve-Path target/debug/dota-server.exe).Path
npm run test:server-api
npm run test:server-security
Remove-Item Env:DOTASTREAMKIT_TEST_SERVER_BIN
```

On Linux and macOS set the same variable to the absolute path of `target/debug/dota-server`. Rebuild bundled minimap art after editing its source images with `npm run build:stock-assets`.

Commit updated generated modules alongside changes to their Rust sources. The parity test replays fixtures against commit `5172c2c` and requires its Git history. To compare the dashboard and OBS implementations in Chromium, run `node scripts/test-dashboard-parity.cjs` and `node scripts/test-overlay-parity.cjs` with Playwright installed and its Chromium browser available. Optionally set `PLAYWRIGHT_MODULE` and `PLAYWRIGHT_BROWSER` to an existing installation. To smoke-test a packaged Windows build, pass its unpacked directory to `scripts/test-windows-launcher.ps1 -ReleaseDirectory <path>`.

## Useful Checks

Run the focused checks before opening a pull request:

```powershell
npm run check
npm run test:prediction-safety
npm run test:game-intel
npm run test:streamer-stats
git diff --check
```

For release packaging work:

```powershell
npm run build:win
npm run build:linux
npm run build:mac
```

## Pull Request Guidelines

- Keep pull requests focused. One behavior change is easier to review than a mixed refactor.
- Match the existing style of the file you are editing.
- Add or update tests when changing prediction safety, GSI lifecycle, Match Intel, streamer stats, or release packaging.
- Update `README.md` when user-facing behavior changes.
- Do not commit local `data/`, OAuth tokens, generated personal screenshots, or private config.
- Explain how you tested the change.

## Text and UI Guidelines

- Use clear human language. Avoid filler and vague feature claims.
- Keep the dashboard useful for repeated stream setup, not just pretty on first launch.
- Overlay changes should be readable in OBS and should not cover critical Dota UI unless that is the feature.
- Twitch prediction behavior should be conservative: do not touch predictions the app did not create.

## Русская версия

Если хочешь помочь проекту, спасибо.

DotaStreamKit - локальный инструмент для Dota 2 стримеров. Изменения должны сохранять главный фокус: надёжная работа GSI, предсказуемый OBS overlay, безопасная автоматизация Twitch Predictions и понятная настройка для обычных пользователей.

Перед началом:

- проверь существующие issues и pull requests;
- для крупных изменений сначала открой issue;
- не публикуй Twitch tokens, client secrets, папку `data/`, OBS credentials и приватные скриншоты;
- security reports отправляй по `SECURITY.md`, а не в публичные issues.

Проверки перед pull request:

```powershell
npm run check
npm run test:prediction-safety
npm run test:game-intel
npm run test:streamer-stats
git diff --check
```

В pull request опиши, что изменилось и как это проверялось. Если изменение видно пользователю, обнови `README.md`.
