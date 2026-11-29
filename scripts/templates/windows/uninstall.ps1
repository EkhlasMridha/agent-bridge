<# Removes AgentBridge config, wrapper, PATH entry and files. Add -RemoveData to also delete history. #>
param([string]$InstallDir = "$env:LOCALAPPDATA\Programs\AgentBridge", [switch]$RemoveData)
$ErrorActionPreference = "Stop"
$exe = Join-Path $InstallDir "agentbridge.exe"
if (Test-Path $exe) {
  & $exe setup all --uninstall
  if ($LASTEXITCODE -ne 0) { throw 'AgentBridge configuration removal failed. No installed files were removed; fix the error and retry.' }
  & $exe daemon stop
  if ($LASTEXITCODE -ne 0) { throw 'Could not stop the AgentBridge daemon. Close sessions, then retry.' }
}
$p = [Environment]::GetEnvironmentVariable("Path","User")
$new = (($p -split ";") | Where-Object { $_ -and $_ -ne $InstallDir }) -join ";"
if ($new -ne $p) { [Environment]::SetEnvironmentVariable("Path", $new, "User") }
if (Test-Path -LiteralPath $exe) { Remove-Item -LiteralPath $exe -Force }
if ((Test-Path -LiteralPath $InstallDir) -and @(Get-ChildItem -LiteralPath $InstallDir -Force).Count -eq 0) {
  Remove-Item -LiteralPath $InstallDir -Force
}
if ($RemoveData) { Remove-Item "$env:LOCALAPPDATA\AgentBridge" -Recurse -Force -ErrorAction SilentlyContinue }
Write-Host "AgentBridge removed. Restart Claude/Codex and PowerShell."
