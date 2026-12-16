$ErrorActionPreference = "Stop"

$GlobalBase = Join-Path $env:LOCALAPPDATA "NurEHaya"
$GlobalCargoTarget = Join-Path $GlobalBase "cargo-target"
$GlobalNodeModules = Join-Path $GlobalBase "node_modules"
New-Item -ItemType Directory -Force -Path $GlobalCargoTarget | Out-Null

# Keep npm dependencies cached globally outside the repository
$FrontNodeModules = Join-Path $PSScriptRoot "frontend\node_modules"
if (-not (Test-Path $FrontNodeModules)) {
    if (-not (Test-Path $GlobalNodeModules)) {
        Write-Host "Installing frontend packages into global store ($GlobalNodeModules)..." -ForegroundColor Cyan
        npm install --prefix frontend
        Move-Item -Path $FrontNodeModules -Destination $GlobalNodeModules
    }
    New-Item -ItemType Junction -Path $FrontNodeModules -Target $GlobalNodeModules | Out-Null
}

# Store Rust build cache outside the repository so the project folder stays lightweight (<30 MB)
$env:CARGO_TARGET_DIR = $GlobalCargoTarget

Write-Host "Building React SPA..." -ForegroundColor Cyan
npm --prefix frontend run build

Write-Host "Starting Nur-e-Haya Rust OS on http://127.0.0.1:5000 (Demo Mode)..." -ForegroundColor Green
$env:FIREBASE_CREDENTIALS_PATH = "__nonexistent__.json"
$env:DEMO_MODE = "true"
$env:HOST = "127.0.0.1"
$env:PORT = "5000"
cargo run --manifest-path backend/Cargo.toml
