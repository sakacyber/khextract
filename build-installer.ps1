# Build the KhmerDoc Analyzer NSIS installer with Tesseract (khm/eng/osd)
# and Poppler (pdftoppm) bundled, so end users install one .exe and
# everything works without installing any library.
#
# Run from PowerShell:
#   cd C:\Users\IT\RustroverProjects\KhmerDocument
#   powershell -ExecutionPolicy Bypass -File .\build-installer.ps1

$ErrorActionPreference = 'Stop'

$ProjectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$SrcTauri = Join-Path $ProjectRoot 'src-tauri'
$Resources = Join-Path $SrcTauri 'resources'

function Reset-Dir($Path) {
    if (Test-Path $Path) { Remove-Item $Path -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $Path | Out-Null
}

function Copy-IfExists($Source, $Dest) {
    if (Test-Path $Source) { Copy-Item $Source $Dest -Recurse -Force }
}

# --- Tesseract -------------------------------------------------------------
$TessSource = 'C:\Program Files\Tesseract-OCR'
if (-not (Test-Path (Join-Path $TessSource 'tesseract.exe'))) {
    $TessSource = 'C:\Program Files (x86)\Tesseract-OCR'
}
if (-not (Test-Path (Join-Path $TessSource 'tesseract.exe'))) {
    throw 'Tesseract not found. Install it first (with Khmer language data), then rerun.'
}

$TessDest = Join-Path $Resources 'tesseract'
Reset-Dir $TessDest
Copy-Item (Join-Path $TessSource 'tesseract.exe') $TessDest
Copy-Item (Join-Path $TessSource '*.dll') $TessDest

$TessdataDest = Join-Path $TessDest 'tessdata'
New-Item -ItemType Directory -Force -Path $TessdataDest | Out-Null
foreach ($lang in @('khm', 'eng', 'osd')) {
    $trained = Join-Path $TessSource "tessdata\$lang.traineddata"
    if (-not (Test-Path $trained)) { throw "Missing $trained" }
    Copy-Item $trained $TessdataDest
}
Copy-IfExists (Join-Path $TessSource 'tessdata\configs') $TessdataDest
Copy-IfExists (Join-Path $TessSource 'tessdata\tessconfigs') $TessdataDest
Copy-IfExists (Join-Path $TessSource 'tessdata\pdf.ttf') $TessdataDest

# --- Poppler (pdftoppm) ----------------------------------------------------
$PopplerBin = $null
$candidates = @('C:\poppler\Library\bin', 'C:\Program Files\poppler\Library\bin')
$wingetPackages = Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Packages'
if (Test-Path $wingetPackages) {
    Get-ChildItem $wingetPackages -Directory |
        Where-Object { $_.Name -like '*Poppler*' } |
        ForEach-Object {
            Get-ChildItem $_.FullName -Directory | ForEach-Object {
                $candidates += (Join-Path $_.FullName 'Library\bin')
            }
        }
}
foreach ($candidate in $candidates) {
    if (Test-Path (Join-Path $candidate 'pdftoppm.exe')) {
        $PopplerBin = $candidate
        break
    }
}
if (-not $PopplerBin) {
    throw 'Poppler pdftoppm.exe not found. Install: winget install --id oschwartz10612.Poppler --exact'
}

$PopplerDest = Join-Path $Resources 'poppler'
Reset-Dir $PopplerDest
$PopplerBinDest = Join-Path $PopplerDest 'bin'
New-Item -ItemType Directory -Force -Path $PopplerBinDest | Out-Null
Copy-Item (Join-Path $PopplerBin 'pdftoppm.exe') $PopplerBinDest
Copy-Item (Join-Path $PopplerBin '*.dll') $PopplerBinDest

# Poppler data files live in <Library>\share\poppler; keep the same
# relative layout (bin\..\share\poppler) inside the bundle.
$PopplerShare = Join-Path (Split-Path -Parent $PopplerBin) 'share\poppler'
if (Test-Path $PopplerShare) {
    $shareDest = Join-Path $PopplerDest 'share'
    New-Item -ItemType Directory -Force -Path $shareDest | Out-Null
    Copy-Item $PopplerShare $shareDest -Recurse -Force
}

foreach ($dir in @($TessDest, $PopplerDest)) {
    $size = (Get-ChildItem $dir -Recurse -File | Measure-Object Length -Sum).Sum
    Write-Host ("Bundled {0}: {1:N1} MB" -f $dir, ($size / 1MB))
}

# --- Build installer -------------------------------------------------------
Push-Location $SrcTauri
try {
    cargo tauri build --bundles nsis
    if ($LASTEXITCODE -ne 0) {
        throw "cargo tauri build failed with exit code $LASTEXITCODE"
    }
}
finally {
    Pop-Location
}

$installer = Get-ChildItem (Join-Path $SrcTauri 'target\release\bundle\nsis') -Filter '*-setup.exe' |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1

Write-Host ''
Write-Host "Installer ready: $($installer.FullName)"
Write-Host ("Size: {0:N1} MB" -f ($installer.Length / 1MB))
