param(
  [Parameter(Mandatory)][ValidateSet("linux-x64","darwin-arm64","darwin-x64")][string]$Configuration,
  [string]$ServerBinary
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$manifestVersion = Select-String -LiteralPath (Join-Path $root "Cargo.toml") -Pattern '^version\s*=\s*"([^"]+)"\s*$'
if (!$manifestVersion) { throw "Missing Rust workspace version in Cargo.toml." }
$version = $manifestVersion.Matches.Groups[1].Value
$releaseName = "DotaStreamKit-$version-$Configuration"
$dist = Join-Path $root "dist"
$target = @{ "linux-x64"="x86_64-unknown-linux-gnu"; "darwin-arm64"="aarch64-apple-darwin"; "darwin-x64"="x86_64-apple-darwin" }[$Configuration]
if (!$ServerBinary) {
  $hostTarget = (& rustc -vV | Select-String '^host: (.+)$').Matches.Groups[1].Value
  if ($hostTarget -ne $target) { throw "Build on $target or supply its compiled -ServerBinary." }
  & cargo build --manifest-path (Join-Path $root "Cargo.toml") --locked --release --target $target -p dota-server
  if ($LASTEXITCODE) { throw "Native server build failed." }
  $ServerBinary = Join-Path $root "target/$target/release/dota-server"
}
if (!(Test-Path -LiteralPath $ServerBinary -PathType Leaf)){throw "Missing native server: $ServerBinary"}
New-Item -ItemType Directory -Force -Path $dist | Out-Null
$stage = New-Item -ItemType Directory -Path (Join-Path $dist ("stage-" + [guid]::NewGuid().ToString("N")))
try {
  $pkg = New-Item -ItemType Directory -Path (Join-Path $stage $releaseName)
  $app = New-Item -ItemType Directory -Path (Join-Path $pkg "app")
  Copy-Item -LiteralPath $ServerBinary -Destination (Join-Path $pkg "DotaStreamKit")
  foreach ($name in @("public","README.md","LICENSE","SECURITY.md","licenses")) {
    Copy-Item -LiteralPath (Join-Path $root $name) -Destination $app -Recurse
  }
  # tar records executable permissions on a Unix host.
  if ($env:OS -eq "Windows_NT") { throw "Archive Unix packages on a Unix host to retain executable permissions." }
  & chmod 755 (Join-Path $pkg "DotaStreamKit")
  if ($LASTEXITCODE) {throw "Could not set server permissions."}
  $archive = Join-Path $stage "$releaseName.tar.gz"
  & tar -czf $archive -C $stage $releaseName
  if ($LASTEXITCODE) { throw "Archiving failed." }
  Move-Item -LiteralPath $archive -Destination (Join-Path $dist "$releaseName.tar.gz") -Force
  Write-Host (Join-Path $dist "$releaseName.tar.gz")
} finally {
  $dir = (Resolve-Path -LiteralPath $stage).Path
  if ((Split-Path $dir -Parent) -eq (Resolve-Path -LiteralPath $dist).Path -and (Split-Path $dir -Leaf) -match '^stage-[0-9a-f]{32}$') {
    Remove-Item -LiteralPath $dir -Recurse -Force
  }
}
