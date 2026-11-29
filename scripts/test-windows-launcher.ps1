param([Parameter(Mandatory=$true)][string]$ReleaseDirectory)

$ErrorActionPreference = 'Stop'
$folder = (Resolve-Path -LiteralPath $ReleaseDirectory).Path
$fixture = Join-Path ([IO.Path]::GetTempPath()) ("DotaStreamKit-launcher-" + [guid]::NewGuid())
[void][IO.Directory]::CreateDirectory($fixture)
$token = 'a' * 64
[IO.File]::WriteAllText((Join-Path $fixture 'config.json'), (@{ dota = @{ gsiToken = $token }; updates = @{ autoCheck = $false; autoInstall = $false } } | ConvertTo-Json))
foreach ($name in 'state', 'twitch-token') {
  [IO.File]::WriteAllText((Join-Path $fixture "$name.json"), '{}')
}

$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
$listener.Start()
$port = $listener.LocalEndpoint.Port
$listener.Stop()
$originalData = $env:DOTASTREAMKIT_DATA_DIR
$originalPort = $env:PORT
$originalBrowser = $env:DOTASTREAMKIT_NO_BROWSER
$originalMigration = $env:DOTASTREAMKIT_SKIP_LEGACY_DATA
$originalUpdates = $env:DOTASTREAMKIT_SKIP_UPDATE_CHECK
try {
  $env:DOTASTREAMKIT_DATA_DIR = $fixture
  $env:DOTASTREAMKIT_NO_BROWSER = '1'
  $env:DOTASTREAMKIT_SKIP_LEGACY_DATA = '1'
  $env:DOTASTREAMKIT_SKIP_UPDATE_CHECK = '1'
  $env:PORT = [string]$port
  $log = Join-Path $fixture 'stderr.txt'
  $launcher = Start-Process -FilePath (Join-Path $folder 'DotaStreamKit.exe') -WorkingDirectory $folder -RedirectStandardError $log -WindowStyle Hidden -PassThru
  $url = "http://127.0.0.1:$port"
  $deadline = (Get-Date).AddSeconds(30)
  do {
    if ($launcher.HasExited) { throw "Launcher exited with $($launcher.ExitCode). $(Get-Content -LiteralPath $log -Raw)" }
    try { $state = Invoke-RestMethod "$url/api/state" -TimeoutSec 1 } catch { Start-Sleep -Milliseconds 200 }
  } until ($state -or (Get-Date) -ge $deadline)
  if (!$state) { throw 'The packaged server did not become ready.' }
  $expectedChild=(Join-Path $folder 'runtime/dota-server.exe')
  if (!(Get-CimInstance Win32_Process -Filter ("ParentProcessId=" + $launcher.Id) | Where-Object ExecutablePath -eq $expectedChild)) {throw 'Launcher did not start the native Rust server.'}
  $overlay = Invoke-WebRequest -UseBasicParsing "$url/overlay.html"
  if ($overlay.StatusCode -ne 200) { throw 'The packaged OBS overlay is unavailable.' }
  $packet = @{ auth = @{token=$token}; map = @{game_state='DOTA_GAMERULES_STATE_GAME_IN_PROGRESS';matchid='847'}; hero = @{id=14} } | ConvertTo-Json
  $null = Invoke-RestMethod "$url/gsi/dota2" -Method Post -ContentType application/json -Body $packet
  if ((Invoke-RestMethod "$url/api/state").state.gsi.heroName -ne 'Pudge') { throw 'Unexpected GSI hero.' }
  $launcher.Refresh()
  # CloseMainWindow skips hidden windows. Close the test process's own top-level window.
  Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class DotaLauncherSmokeWindow {
  public delegate bool Visitor(IntPtr handle, IntPtr unused);
  [DllImport("user32.dll")] public static extern bool EnumThreadWindows(uint thread, Visitor visitor, IntPtr unused);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr handle, System.Text.StringBuilder text, int size);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr handle, uint message, IntPtr wparam, IntPtr lparam);
  public static void Close(uint thread) {
    EnumThreadWindows(thread, (window, unused) => {
      var text = new System.Text.StringBuilder(128);
      GetWindowText(window, text, text.Capacity);
      if (text.ToString() == "DotaStreamKit") PostMessage(window, 0x10, IntPtr.Zero, IntPtr.Zero);
      return true;
    }, IntPtr.Zero);
  }
}
'@
  foreach ($thread in $launcher.Threads) { [DotaLauncherSmokeWindow]::Close($thread.Id) }
  if (!$launcher.WaitForExit(5000)) { throw 'The launcher did not close gracefully.' }
  $tcp = [Net.Sockets.TcpClient]::new()
  try { $tcp.Connect('127.0.0.1', $port) } catch [Net.Sockets.SocketException] {}
  try { if ($tcp.Connected) { throw 'The child server was left running.' } } finally { $tcp.Dispose() }
  Write-Output 'Packaged dashboard, OBS, GSI and graceful shutdown passed.'
} finally {
  if ($launcher -and !$launcher.HasExited) {
    Get-CimInstance Win32_Process -Filter ("ParentProcessId=" + $launcher.Id) | Where-Object {
      $_.ExecutablePath -eq (Join-Path $folder 'runtime/dota-server.exe')
    } | ForEach-Object { Stop-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }
    $launcher.Kill()
    $launcher.WaitForExit()
  }
  $env:DOTASTREAMKIT_DATA_DIR = $originalData
  $env:PORT = $originalPort
  $env:DOTASTREAMKIT_NO_BROWSER = $originalBrowser
  $env:DOTASTREAMKIT_SKIP_LEGACY_DATA = $originalMigration
  $env:DOTASTREAMKIT_SKIP_UPDATE_CHECK = $originalUpdates
  $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
  $resolved = (Resolve-Path -LiteralPath $fixture).Path
  if ([IO.Path]::GetDirectoryName($resolved).TrimEnd('\') -eq $tempRoot.TrimEnd('\') -and [IO.Path]::GetFileName($resolved) -like 'DotaStreamKit-launcher-*') {
    Remove-Item -LiteralPath $resolved -Recurse -Force
  }
}
