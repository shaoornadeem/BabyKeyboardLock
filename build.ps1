# PowerShell Build Script for BabyLock
# Builds the ultra-lightweight release binary (< 1 MB)

$ErrorActionPreference = "Stop"

Write-Host "========================================" -ForegroundColor Cyan
Write-Host " Building BabyLock (Release Profile)    " -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan

# 1. Check or generate icons if needed
if (-not (Test-Path "assets\icon_unlocked.ico") -or -not (Test-Path "assets\icon_locked.ico")) {
    Write-Host "[*] Generating multi-resolution icon assets..." -ForegroundColor Yellow
    python generate_icons.py
}

# 1b. Check or generate play mode assets if needed
if (-not (Test-Path "assets\themes\farm\theme.toml") -or -not (Test-Path "assets\phonics\a.png")) {
    Write-Host "[*] Generating Play Mode themes and phonics assets..." -ForegroundColor Yellow
    python generate_play_assets.py
}

# 1c. Check or generate cute voice assets if needed
if (-not (Test-Path "assets\voice\cute_girl\a.wav") -or -not (Test-Path "assets\voice\cute_boy\a.wav")) {
    Write-Host "[*] Generating Cute Voice assets..." -ForegroundColor Yellow
    python generate_voices.py
}

# 1d. Check or generate number card assets if needed
if (-not (Test-Path "assets\numbers\0.png") -or -not (Test-Path "assets\numbers\9.png")) {
    Write-Host "[*] Generating Play Mode number card assets (0-9)..." -ForegroundColor Yellow
    python generate_number_art.py
}

# 1e. Check or generate category subsection assets if needed
if (-not (Test-Path "assets\fruits\a.png") -or -not (Test-Path "assets\vegetables\a.png")) {
    Write-Host "[*] Generating Play Mode Category Subsection assets (Fruits, Veggies, Animals, Body Parts)..." -ForegroundColor Yellow
    python generate_category_subsections.py
}

# 2. Compile with cargo release profile
Write-Host "[*] Compiling optimized release binary with cargo..." -ForegroundColor Yellow
$cargo = "$env:USERPROFILE\.cargo\bin\cargo.exe"
if (-not (Test-Path $cargo)) {
    $cargo = "cargo"
}

& $cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Error "Cargo release build failed."
    exit 1
}

# Stop any running instance before overwriting babylock.exe
Get-Process -Name "babylock" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400

# 3. Copy binary and manifest to project root
$sourceExe = "target\release\babylock.exe"
$destExe = "babylock.exe"

Copy-Item -Path $sourceExe -Destination $destExe -Force
Copy-Item -Path "app.manifest" -Destination "babylock.exe.manifest" -Force

$exeItem = Get-Item $destExe
$sizeKB = [math]::Round($exeItem.Length / 1KB, 2)
$sizeMB = [math]::Round($exeItem.Length / 1MB, 2)

Write-Host "----------------------------------------" -ForegroundColor Green
Write-Host " Build Complete!" -ForegroundColor Green
Write-Host " Output binary: $destExe" -ForegroundColor Green
Write-Host " Binary size:   $sizeKB KB ($sizeMB MB)" -ForegroundColor Green
Write-Host "----------------------------------------" -ForegroundColor Green
