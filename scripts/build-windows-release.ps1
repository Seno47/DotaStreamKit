param(
  [ValidatePattern('^[A-Za-z0-9][A-Za-z0-9._-]*$')]
  [string]$Configuration = "win-x64"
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
if (!(Get-Command cmake -ErrorAction SilentlyContinue)) {
  $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio/Installer/vswhere.exe"
  if (Test-Path -LiteralPath $vswhere) {
    $tool = & $vswhere -latest -products * -find 'Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe' | Select-Object -First 1
    if ($tool) { $env:Path = (Split-Path $tool) + ';' + $env:Path }
  }
}
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (!$cargo) {
  $cargoPath = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
  if (!(Test-Path -LiteralPath $cargoPath)) { throw "Install the stable Rust toolchain to build the Windows release." }
} else {
  $cargoPath = $cargo.Source
}
$targetDir = Join-Path $root "target"
& $cargoPath build --locked --release --manifest-path (Join-Path $root "Cargo.toml") --target-dir $targetDir -p dota-launcher -p dota-updater -p dota-server
if ($LASTEXITCODE -ne 0) { throw "Rust Windows compilation failed." }

if (Test-Path $releaseRoot) {
  Remove-Item -LiteralPath $releaseRoot -Recurse -Force
}
if (Test-Path $zipPath) {
  Remove-Item -LiteralPath $zipPath -Force
}

New-Item -ItemType Directory -Force -Path $appDir, $runtimeDir | Out-Null

Copy-Item -LiteralPath (Join-Path $targetDir "release/dota-server.exe") -Destination $runtimeDir
foreach ($item in @("README.md", "LICENSE", "SECURITY.md", "public")) {
  Copy-Item -LiteralPath (Join-Path $root $item) -Destination $appDir -Recurse -Force
}
$scriptDir = New-Item -ItemType Directory -Path (Join-Path $appDir "scripts") -Force
Copy-Item -LiteralPath (Join-Path $root "scripts/pick-screen-region.ps1") -Destination $scriptDir

Copy-Item -LiteralPath (Join-Path $targetDir "release\DotaStreamKit.exe") -Destination $launcherExe
Copy-Item -LiteralPath (Join-Path $targetDir "release\DotaStreamKitUpdater.exe") -Destination $updaterExe

Compress-Archive -LiteralPath $releaseRoot -DestinationPath $zipPath -CompressionLevel Optimal

Write-Host "Built release:"
Write-Host "  $releaseRoot"
Write-Host "  $zipPath"
