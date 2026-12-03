# ==============================================================================
# BabyLock Microsoft Store Packaging Script
# Builds release binary, visual assets, and generates the Store-compliant installer
# ==============================================================================

$ErrorActionPreference = "Stop"

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host " Building BabyLock Store Package & Installer              " -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Compile Optimized Release Binary
Write-Host "[1/5] Compiling optimized release binary with cargo..." -ForegroundColor Yellow
$cargo = "$env:USERPROFILE\.cargo\bin\cargo.exe"
if (-not (Test-Path $cargo)) {
    $cargo = "cargo"
}

& $cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Error "Cargo build failed."
    exit 1
}

try {
    Copy-Item -Path "target\release\babylock.exe" -Destination "babylock.exe" -Force -ErrorAction Stop
} catch {
    Write-Host "  -> babylock.exe in root is currently running; installer packages target\release\babylock.exe." -ForegroundColor Yellow
}
Copy-Item -Path "app.manifest" -Destination "babylock.exe.manifest" -Force
Write-Host "  -> Release binary ready for installer." -ForegroundColor Green

# 2. Verify Theme and Phonics Assets
Write-Host "[2/5] Checking Play Mode and Phonics assets..." -ForegroundColor Yellow
if (-not (Test-Path "assets\themes\farm\theme.toml") -or -not (Test-Path "assets\phonics\a.png")) {
    python generate_play_assets.py
}

# 3. Verify Cute Voice Assets
Write-Host "[3/5] Checking Cute Voice assets (Girl & Boy)..." -ForegroundColor Yellow
if (-not (Test-Path "assets\voice\cute_girl\a.wav") -or -not (Test-Path "assets\voice\cute_boy\a.wav")) {
    python generate_voices.py
}

# 4. Generate Microsoft Store Icons and Screenshots
Write-Host "[4/5] Generating Microsoft Store visual kit (icons & screenshots)..." -ForegroundColor Yellow
python store_listing\generate_store_assets.py

# 5. Compile Installer with Inno Setup
Write-Host "[5/5] Compiling Microsoft Store installer with Inno Setup..." -ForegroundColor Yellow

$isccPath = ""
if (Test-Path "tools\inno\ISCC.exe") {
    $isccPath = (Resolve-Path "tools\inno\ISCC.exe").Path
} elseif (Test-Path "C:\Program Files (x86)\Inno Setup 6\ISCC.exe") {
    $isccPath = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
} elseif (Test-Path "C:\Program Files\Inno Setup 6\ISCC.exe") {
    $isccPath = "C:\Program Files\Inno Setup 6\ISCC.exe"
} else {
    $cmd = Get-Command iscc -ErrorAction SilentlyContinue
    if ($cmd) {
        $isccPath = $cmd.Source
    }
}

if (-not $isccPath) {
    Write-Error "Inno Setup compiler (ISCC.exe) not found. Please install Inno Setup 6."
    exit 1
}

if (-not (Test-Path "dist")) {
    New-Item -ItemType Directory -Path "dist" | Out-Null
}

& "$isccPath" "installer.iss"
if ($LASTEXITCODE -ne 0) {
    Write-Error "Inno Setup compilation failed."
    exit 1
}

$installer = Get-Item "dist\BabyLock_Setup_v1.0.0.exe"
$sizeMB = [math]::Round($installer.Length / 1MB, 2)
$hash = (Get-FileHash $installer.FullName -Algorithm SHA256).Hash

Write-Host "----------------------------------------------------------" -ForegroundColor Green
Write-Host " Package Built Successfully!" -ForegroundColor Green
Write-Host " Output Installer: $($installer.FullName)" -ForegroundColor Green
Write-Host " File Size:        $sizeMB MB" -ForegroundColor Green
Write-Host " SHA256 Checksum:  $hash" -ForegroundColor Green
Write-Host "----------------------------------------------------------" -ForegroundColor Green
Write-Host " Store Submission Files Ready in: 'store_listing\'" -ForegroundColor Cyan
Write-Host " 1. Installer:     dist\BabyLock_Setup_v1.0.0.exe"
Write-Host " 2. Listing Text:  store_listing\STORE_LISTING.md"
Write-Host " 3. Privacy Page:  store_listing\privacy_policy.html"
Write-Host " 4. Store Icons:   store_listing\Square512x512Logo.png, etc."
Write-Host " 5. Screenshots:   store_listing\Screenshot_*.png"
Write-Host "==========================================================" -ForegroundColor Cyan
