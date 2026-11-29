param(
  [ValidatePattern('^[A-Za-z0-9][A-Za-z0-9._-]*$')]
  [string]$Configuration = "win-x64",
  [string]$NodeExe = "C:\Program Files\nodejs\node.exe"
)

$ErrorActionPreference = "Stop"

$root = Resolve-Path (Join-Path $PSScriptRoot "..")
$version = (Get-Content (Join-Path $root "package.json") -Raw | ConvertFrom-Json).version
$dist = Join-Path $root "dist"
$releaseName = "DotaStreamKit-$version-$Configuration"
$releaseRoot = Join-Path $dist $releaseName
$appDir = Join-Path $releaseRoot "app"
$runtimeDir = Join-Path $releaseRoot "runtime"
$launcherExe = Join-Path $releaseRoot "DotaStreamKit.exe"
$updaterExe = Join-Path $releaseRoot "DotaStreamKitUpdater.exe"
$zipPath = Join-Path $dist "$releaseName.zip"
$distPrefix = [IO.Path]::GetFullPath($dist) + [IO.Path]::DirectorySeparatorChar
foreach ($destination in @($releaseRoot, $zipPath)) {
  if (![IO.Path]::GetFullPath($destination).StartsWith($distPrefix, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Release output is outside the dist directory."
  }
}
if (!(Test-Path $NodeExe)) {
  throw "Node runtime not found: $NodeExe"
}
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (!$cargo) {
  $cargoPath = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
  if (!(Test-Path -LiteralPath $cargoPath)) { throw "Install the stable Rust toolchain to build the Windows release." }
} else {
  $cargoPath = $cargo.Source
}
$targetDir = Join-Path $root "target"
& $cargoPath build --locked --release --manifest-path (Join-Path $root "Cargo.toml") --target-dir $targetDir -p dota-launcher -p dota-updater
if ($LASTEXITCODE -ne 0) { throw "Rust launcher/updater compilation failed." }

if (Test-Path $releaseRoot) {
  Remove-Item -LiteralPath $releaseRoot -Recurse -Force
}
if (Test-Path $zipPath) {
  Remove-Item -LiteralPath $zipPath -Force
}

New-Item -ItemType Directory -Force -Path $appDir, $runtimeDir | Out-Null

Copy-Item -LiteralPath $NodeExe -Destination (Join-Path $runtimeDir "node.exe") -Force

$items = @(
  "package.json",
  "package-lock.json",
  "README.md",
  "LICENSE",
  "SECURITY.md",
  "src",
  "public",
  "scripts",
  "node_modules"
)

foreach ($item in $items) {
  $source = Join-Path $root $item
  $target = Join-Path $appDir $item
  if (!(Test-Path $source)) {
    throw "Missing release item: $item"
  }
  Copy-Item -LiteralPath $source -Destination $target -Recurse -Force
}

Remove-Item -LiteralPath (Join-Path $appDir "scripts\launcher") -Recurse -Force -ErrorAction SilentlyContinue

Copy-Item -LiteralPath (Join-Path $targetDir "release\DotaStreamKit.exe") -Destination $launcherExe
Copy-Item -LiteralPath (Join-Path $targetDir "release\DotaStreamKitUpdater.exe") -Destination $updaterExe

Compress-Archive -LiteralPath $releaseRoot -DestinationPath $zipPath -CompressionLevel Optimal

Write-Host "Built release:"
Write-Host "  $releaseRoot"
Write-Host "  $zipPath"
