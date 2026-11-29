<# Removes AgentBridge config, wrapper, PATH entry and files. Add -RemoveData to also delete history. #>
param([string]$InstallDir = "$env:LOCALAPPDATA\Programs\AgentBridge", [switch]$RemoveData)
$ErrorActionPreference = "Continue"
$exe = Join-Path $InstallDir "agentbridge.exe"
if (Test-Path $exe) {
  & $exe daemon stop 2>$null | Out-Null
  & $exe setup all --uninstall
  Start-Sleep -Milliseconds 800
}
$p = [Environment]::GetEnvironmentVariable("Path","User")
$new = (($p -split ";") | Where-Object { $_ -and $_ -ne $InstallDir }) -join ";"
if ($new -ne $p) { [Environment]::SetEnvironmentVariable("Path", $new, "User") }
if (Test-Path $InstallDir) { Remove-Item $InstallDir -Recurse -Force }
if ($RemoveData) { Remove-Item "$env:LOCALAPPDATA\AgentBridge" -Recurse -Force -ErrorAction SilentlyContinue }
Write-Host "AgentBridge removed. Restart Claude/Codex and PowerShell."
