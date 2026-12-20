<#
.SYNOPSIS
  Build Windows x64 release artifacts (.exe, .msi, .zip) for
  FIRMA v0.4.1 — both CLI (firmac.exe) and Desktop GUI (FIRMA Studio).
#>
$ErrorActionPreference = "Stop"

$Root      = Split-Path -Parent $MyInvocation.MyCommand.Path
$Parent    = Split-Path -Parent $Root
$StudioDir = Join-Path $Root "studio"
$DistDir   = Join-Path $Root "dist"
$StageDir  = Join-Path $DistDir "staging"
$BinStage  = Join-Path $StageDir "bin"
$Version   = "0.4.1"

# Use a short Cargo target directory to prevent Windows MAX_PATH (260-char) MSVC LNK1104 errors
$ShortTarget = Join-Path $env:TEMP "firma_build"
New-Item -ItemType Directory -Force -Path $ShortTarget | Out-Null
$env:CARGO_TARGET_DIR = $ShortTarget

Set-Location $Root
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

Write-Host "=== [1/5] Running Rust unit tests (workspace + firma-fosi) ===" -ForegroundColor Cyan
cargo test --workspace
if ($LASTEXITCODE -ne 0) { throw "cargo test --workspace failed with exit code $LASTEXITCODE" }
cargo test -p firma-fosi
if ($LASTEXITCODE -ne 0) { throw "cargo test -p firma-fosi failed with exit code $LASTEXITCODE" }

Write-Host "=== [2/5] Building CLI release executables (firmac.exe + vectrac.exe) ===" -ForegroundColor Cyan
cargo build --release --workspace
if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
$CliExe = Join-Path $ShortTarget "release\firmac.exe"
$VectraExe = Join-Path $ShortTarget "release\vectrac.exe"
if (-not (Test-Path $CliExe)) {
    throw "Build succeeded but firmac.exe was not found at $CliExe"
}
if (-not (Test-Path $VectraExe)) {
    throw "Build succeeded but vectrac.exe was not found at $VectraExe"
}

Write-Host "=== [3/5] Building FIRMA Studio Desktop GUI (.exe + .msi via Tauri 2) ===" -ForegroundColor Cyan
# Reuse icons from parent FIRMA Studio if present so Tauri bundler has valid Windows icons
$ParentIcons = Join-Path $Parent "studio\src-tauri\icons"
$StudioIcons = Join-Path $StudioDir "src-tauri\icons"
if ((Test-Path $ParentIcons) -and -not (Test-Path $StudioIcons)) {
    Copy-Item -Recurse -Force $ParentIcons $StudioIcons
}

Push-Location $StudioDir
if (-not (Test-Path (Join-Path $StudioDir "node_modules"))) {
    npm install
    if ($LASTEXITCODE -ne 0) { throw "npm install failed with exit code $LASTEXITCODE" }
}
npm run tauri build
if ($LASTEXITCODE -ne 0) { throw "npm run tauri build failed with exit code $LASTEXITCODE" }
Pop-Location

$GuiExe = Join-Path $ShortTarget "release\firma-studio.exe"
if (-not (Test-Path $GuiExe)) {
    throw "GUI build did not produce expected executable at $GuiExe"
}
$MsiOut = Get-ChildItem (Join-Path $ShortTarget "release\bundle\msi") -Filter "*.msi" -ErrorAction SilentlyContinue | Select-Object -First 1
$NsisOut = Get-ChildItem (Join-Path $ShortTarget "release\bundle\nsis") -Filter "*.exe" -ErrorAction SilentlyContinue | Select-Object -First 1

Write-Host "=== [4/5] Staging distribution bundle ===" -ForegroundColor Cyan
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $BinStage | Out-Null

Copy-Item $CliExe (Join-Path $BinStage "firmac.exe")
Copy-Item $CliExe (Join-Path $DistDir  "firmac.exe")
Copy-Item $VectraExe (Join-Path $BinStage "vectrac.exe")
Copy-Item $VectraExe (Join-Path $DistDir  "vectrac.exe")

if (Test-Path $GuiExe) {
    Copy-Item $GuiExe (Join-Path $StageDir "FIRMA-Studio.exe")
    Copy-Item $GuiExe (Join-Path $DistDir  "FIRMA-Studio-$Version-windows-x64.exe")
}
if ($MsiOut) {
    Copy-Item $MsiOut.FullName (Join-Path $DistDir "FIRMA-Studio-$Version-windows-x64.msi")
}
if ($NsisOut) {
    Copy-Item $NsisOut.FullName (Join-Path $DistDir "FIRMA-Studio-$Version-windows-x64-setup.exe")
}

# Bundle parent FIRMA solvers/bin and runnable .frm examples if present
$ParentSolvers = Join-Path $Parent "solvers"
if (Test-Path $ParentSolvers) { Copy-Item -Recurse -Force $ParentSolvers (Join-Path $StageDir "solvers") }

Copy-Item (Join-Path $Root "README.md")             $StageDir
Copy-Item (Join-Path $Root "SECURITY.md")           $StageDir
Copy-Item (Join-Path $Root "LICENSE")               $StageDir
Copy-Item -Recurse -Force (Join-Path $Root "docs")     (Join-Path $StageDir "docs")
New-Item -ItemType Directory -Force -Path (Join-Path $StageDir "examples") | Out-Null
$ParentExamples = Join-Path $Parent "examples"
if (Test-Path $ParentExamples) {
    Copy-Item -Recurse -Force (Join-Path $ParentExamples "*") (Join-Path $StageDir "examples")
}
Copy-Item -Recurse -Force (Join-Path $Root "examples\*") (Join-Path $StageDir "examples")

# Strip internal specs, unpublished manuscripts and LaTeX build artifacts from the public bundle
$ExcludeRe = '(?i)(\\docs\\agents\\|\\springer_book\\|Springer_BookSubmarine|SPRINGER_BOOK_PROPOSAL|05-ai-agent-runtime|01_agentic_unit_commitment|\.(aux|bbl|bcf|blg|lof|lol|lot|out|toc|log|synctex\.gz|run\.xml|fls|fdb_latexmk)$)'
Get-ChildItem $StageDir -Recurse -File | Where-Object { $_.FullName -match $ExcludeRe } | Remove-Item -Force
Get-ChildItem $StageDir -Recurse -Directory | Sort-Object { $_.FullName.Length } -Descending |
    Where-Object { -not (Get-ChildItem $_.FullName -Force) } | Remove-Item -Force

Write-Host "=== [5/5] Creating portable .zip archive & SHA-256 checksums ===" -ForegroundColor Cyan
$ZipPath = Join-Path $DistDir "FIRMA-$Version-windows-x64.zip"
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path "$StageDir\*" -DestinationPath $ZipPath -CompressionLevel Optimal

$Checksums = Get-ChildItem $DistDir -File | Where-Object { $_.Extension -in ".exe", ".zip", ".msi" } | ForEach-Object {
    $h = (Get-FileHash $_.FullName -Algorithm SHA256).Hash
    "$h  $($_.Name)"
}
$Checksums | Set-Content (Join-Path $DistDir "SHA256SUMS.txt") -Encoding UTF8

Write-Host "`n=== Release Artifacts Ready in $DistDir ===" -ForegroundColor Green
Get-ChildItem $DistDir -File | Format-Table Name, Length, LastWriteTime -AutoSize
