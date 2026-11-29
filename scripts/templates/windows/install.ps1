<#
 AgentBridge installer (Windows, per-user, no admin needed).
 Usage:  powershell -ExecutionPolicy Bypass -File install.ps1 [-DryRun] [-NoWrapper] [-SkipPath] [-InstallDir <path>] [-Autonomy auto|ask]
#>
param(
  [string]$InstallDir = "$env:LOCALAPPDATA\Programs\AgentBridge",
  [switch]$DryRun, [switch]$NoWrapper, [switch]$SkipPath,
  [ValidateSet('auto','ask')][string]$Autonomy = 'auto'
)
$ErrorActionPreference = "Stop"
$src = Join-Path $PSScriptRoot "agentbridge.exe"
if (-not (Test-Path $src)) { throw "agentbridge.exe not found next to install.ps1" }
$exe = Join-Path $InstallDir "agentbridge.exe"

Write-Host "AgentBridge installer" -ForegroundColor Cyan
foreach ($t in "claude","codex") {
  $c = Get-Command $t -ErrorAction SilentlyContinue
  if ($c) { Write-Host "  found $t : $($c.Source)" }
  elseif ($t -eq 'codex') { Write-Host "  Codex CLI absent; Desktop configuration will still be installed" }
  else { Write-Warning "Claude CLI not found on PATH; Claude setup will be skipped" }
}
Write-Host "  install dir : $InstallDir"
if ($DryRun) { Write-Host "[dry run] nothing will be changed" -ForegroundColor Yellow }

# Preflight BEFORE daemon shutdown or any changes. Loaded Windows executables
# cannot be overwritten, including per-session MCP gateway processes.
if (Test-Path -LiteralPath $exe) {
  $target = [IO.Path]::GetFullPath($exe)
  $gateways = @(Get-CimInstance Win32_Process -Filter "Name = 'agentbridge.exe'" -ErrorAction Stop | Where-Object {
    $_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -eq $target -and
    $_.CommandLine -match '(?i)\bmcp\s+serve\b'
  })
  if ($gateways.Count -gt 0) {
    throw "AgentBridge is in use by Claude/Codex MCP sessions (PID $($gateways.ProcessId -join ', ')). Close those sessions, then retry. The daemon has not been stopped."
  }
}

# 1. copy exe after safe preflight and actual daemon exit
if (-not $DryRun) {
  if (Test-Path -LiteralPath $exe) {
    $target = [IO.Path]::GetFullPath($exe)
    $daemons = @(Get-CimInstance Win32_Process -Filter "Name = 'agentbridge.exe'" -ErrorAction Stop | Where-Object {
      $_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -eq $target -and
      $_.CommandLine -match '(?i)\bdaemon\s+run\b'
    })
    if ($daemons.Count -gt 0) {
      & $exe daemon stop
      if ($LASTEXITCODE -ne 0) { throw 'Could not stop the existing AgentBridge daemon; installation was not updated.' }
      foreach ($daemon in $daemons) {
        Wait-Process -Id $daemon.ProcessId -Timeout 15 -ErrorAction SilentlyContinue
      }
      # `daemon stop` only reaches the daemon recorded in daemon.json. Older builds could leave a second,
      # orphaned daemon behind. These are daemons of this exact executable (never sessions, which the
      # preflight above already refused), and all state is in SQLite, so ending a survivor is safe.
      foreach ($daemon in $daemons) {
        if (Get-Process -Id $daemon.ProcessId -ErrorAction SilentlyContinue) {
          Write-Host "  stopping leftover AgentBridge daemon PID $($daemon.ProcessId)"
          Stop-Process -Id $daemon.ProcessId -Force -ErrorAction SilentlyContinue
          Wait-Process -Id $daemon.ProcessId -Timeout 10 -ErrorAction SilentlyContinue
          if (Get-Process -Id $daemon.ProcessId -ErrorAction SilentlyContinue) {
            throw "AgentBridge daemon PID $($daemon.ProcessId) could not be stopped. Close sessions, then retry."
          }
        }
      }
    }
    try {
      $handle = [IO.File]::Open($exe, [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
      $handle.Dispose()
    } catch { throw "AgentBridge executable is still in use. Close Claude/Codex sessions, then retry. $($_.Exception.Message)" }
  }
  New-Item -ItemType Directory -Force $InstallDir | Out-Null
  try { Copy-Item $src $exe -Force } catch {
    throw "Could not overwrite $exe. Close Claude/Codex sessions that use AgentBridge and retry."
  }
}
Write-Host "  copy exe    : $exe"

# 2. user PATH
if (-not $SkipPath) {
  $p = [Environment]::GetEnvironmentVariable("Path","User")
  if (($p -split ";") -notcontains $InstallDir) {
    Write-Host "  add to PATH : $InstallDir (user)"
    if (-not $DryRun) { [Environment]::SetEnvironmentVariable("Path", (([string]$p).TrimEnd(";") + ";" + $InstallDir).TrimStart(';'), "User") }
  }
}

# 3. configure Claude + Codex using the INSTALLED exe path
$args2 = @("setup","all","--autonomy",$Autonomy)
if ($DryRun) { $args2 += "--dry-run" }
if ($NoWrapper) { $args2 += "--no-wrapper" }
$runner = if ($DryRun) { $src } else { $exe }
$previousInstallExe = $env:AGENTBRIDGE_INSTALL_EXE
try {
  if ($DryRun) { $env:AGENTBRIDGE_INSTALL_EXE = $exe }
  & $runner @args2
  if ($LASTEXITCODE -ne 0) { throw "AgentBridge setup failed (exit $LASTEXITCODE). Review per-provider results above, fix the error, then rerun setup all." }
} finally { $env:AGENTBRIDGE_INSTALL_EXE = $previousInstallExe }

Write-Host "`nDone." -ForegroundColor Green
Write-Host "Next: restart Codex, open a NEW PowerShell, then run claude (use 'claude --resume' to reopen an existing conversation)."
Write-Host "Check: agentbridge doctor"
Write-Host "Note: automatic activation is unverified until you run the acceptance test in README.txt."
