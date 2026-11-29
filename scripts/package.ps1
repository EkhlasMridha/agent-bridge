# Builds dist\AgentBridge-<version>-win-x64.zip (exe + installer + README + checksum)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$env:CARGO_INCREMENTAL = "0"
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\agentbridge-target" }
Push-Location $root
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "build failed" }
$ver = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$stage = Join-Path $root "dist\AgentBridge-$ver-win-x64"
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "$env:CARGO_TARGET_DIR\release\agentbridge.exe" $stage
Copy-Item "$root\scripts\templates\windows\*" $stage
Copy-Item "$root\integrations" $stage -Recurse
Copy-Item "$root\docs\SETUP_GUIDE.md","$root\docs\provider-capabilities.md" $stage
$zip = "$stage.zip"
Remove-Item $zip -Force -ErrorAction SilentlyContinue
Compress-Archive -Path "$stage\*" -DestinationPath $zip
$h = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"$h  $(Split-Path $zip -Leaf)" | Set-Content "$stage.SHA256SUMS.txt" -Encoding ascii
Pop-Location
Write-Host "Created $zip"; Write-Host "SHA256 $h"
