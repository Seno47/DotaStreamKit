param(
  [ValidateSet("linux-x64")][string]$Configuration = "linux-x64",
  [string]$ServerBinary
)
& (Join-Path $PSScriptRoot "build-unix-release.ps1") -Configuration $Configuration -ServerBinary $ServerBinary
