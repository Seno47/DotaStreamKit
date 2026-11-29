param(
  [ValidateSet("darwin-x64","darwin-arm64")][string[]]$Configurations,
  [string]$ServerBinary
)
if (!$Configurations) {
  $Configurations = if ([System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -eq 'Arm64') { @("darwin-arm64") } else { @("darwin-x64") }
}
if ($ServerBinary -and $Configurations.Count -ne 1) { throw "Specify one configuration for a prebuilt binary." }
foreach ($config in $Configurations) {
  & (Join-Path $PSScriptRoot "build-unix-release.ps1") -Configuration $config -ServerBinary $ServerBinary
}
