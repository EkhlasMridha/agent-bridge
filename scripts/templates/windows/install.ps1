<#
 AgentBridge installer (Windows, per-user, no admin needed).
 Usage:  powershell -ExecutionPolicy Bypass -File install.ps1 [-DryRun] [-NoWrapper] [-SkipPath] [-InstallDir <path>]
#>
param(
  [string]$InstallDir = "$env:LOCALAPPDATA\Programs\AgentBridge",
  [switch]$DryRun, [switch]$NoWrapper, [switch]$SkipPath
)
$ErrorActionPreference = "Stop"
$src = Join-Path $PSScriptRoot "agentbridge.exe"
if (-not (Test-Path $src)) { throw "agentbridge.exe not found next to install.ps1" }
$exe = Join-Path $InstallDir "agentbridge.exe"

Write-Host "AgentBridge installer" -ForegroundColor Cyan
foreach ($t in "claude","codex") {
  $c = Get-Command $t -ErrorAction SilentlyContinue
  if ($c) { Write-Host "  found $t : $($c.Source)" } else { Write-Warning "$t not found on PATH (that provider will be skipped/limited)" }
}
Write-Host "  install dir : $InstallDir"
if ($DryRun) { Write-Host "[dry run] nothing will be changed" -ForegroundColor Yellow }

# 1. copy exe (stop old daemon first so the file is not locked)
if (-not $DryRun) {
  if (Test-Path $exe) { try { & $exe daemon stop 2>$null | Out-Null; Start-Sleep -Milliseconds 800 } catch {} }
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
    if (-not $DryRun) { [Environment]::SetEnvironmentVariable("Path", ($p.TrimEnd(";") + ";" + $InstallDir), "User") }
  }
}

# 3. configure Claude + Codex using the INSTALLED exe path
$args2 = @("setup","all")
if ($DryRun) { $args2 += "--dry-run" }
if ($NoWrapper) { $args2 += "--no-wrapper" }
$runner = if ($DryRun) { $src } else { $exe }
if ($DryRun) { $env:AGENTBRIDGE_INSTALL_EXE = $exe }
& $runner @args2
if ($LASTEXITCODE -ne 0) { Write-Warning "setup exited with code $LASTEXITCODE" }

Write-Host "`nDone." -ForegroundColor Green
Write-Host "Next: restart Codex, open a NEW PowerShell, then run claude (use 'claude --resume' to reopen an existing conversation)."
Write-Host "Check: agentbridge doctor"
Write-Host "Note: automatic activation is unverified until you run the acceptance test in README.txt."
