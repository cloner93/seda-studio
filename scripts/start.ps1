$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
$Port = if ($env:SEDA_PORT) { $env:SEDA_PORT } else { "8765" }
$HostAddr = if ($env:SEDA_HOST) { $env:SEDA_HOST } else { "0.0.0.0" }

if (-not (Test-Path "$RootDir\engine\target\release\seda-engine.exe") -and (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "Building native Rust + TinyASR engine..."
    Push-Location "$RootDir\engine"
    cargo build --release
    Pop-Location
}

if (-not (Test-Path "$RootDir\frontend\dist\index.html")) {
    Write-Host "Building frontend PWA..."
    Push-Location "$RootDir\frontend"
    npm install
    npm run build
    Pop-Location
}

Write-Host ""
Write-Host "====================================================="
Write-Host "  Seda Studio"
Write-Host "  Local URL: http://127.0.0.1:$Port"
Write-Host "====================================================="
Write-Host ""

Set-Location "$RootDir\backend"
& ".\.venv\Scripts\python.exe" -m uvicorn app.main:app --host $HostAddr --port $Port
