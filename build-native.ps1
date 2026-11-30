# Build the Windows-native C# Desktop Sticky Notes application.
$ErrorActionPreference = "Stop"

$projectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$sourceDir = Join-Path $projectRoot "native-src"
$outputDir = Join-Path $projectRoot "ZenNotes-Desktop"
# Explicitly construct Unicode Chinese filename to guarantee 100% encoding independence on all PowerShell versions
$exeName = [System.Text.Encoding]::UTF8.GetString([byte[]]@(0xE6, 0xA1, 0x8C, 0xE9, 0x9D, 0xA2, 0xE4, 0xBE, 0xBF, 0xE7, 0xAD, 0xBE)) + ".exe"
$outputExe = Join-Path $outputDir $exeName
$buildExe = Join-Path $outputDir "ZenNotes_build.exe"
$iconPath = Join-Path $projectRoot "app-icon.ico"

# Ensure output folder exists
if (-not (Test-Path $outputDir)) {
    New-Item -ItemType Directory -Path $outputDir -Force | Out-Null
}

# The icon is embedded in the exe; drop the loose copy older builds placed here.
$looseIcon = Join-Path $outputDir "app-icon.ico"
if (Test-Path $looseIcon) {
    Remove-Item -LiteralPath $looseIcon -Force -ErrorAction SilentlyContinue
}

# Clean up any unexpected / garbled / legacy exe files in the output directory
Get-ChildItem -Path $outputDir -Filter "*.exe" -File | ForEach-Object {
    if ($_.Name -ne $exeName) {
        Remove-Item -LiteralPath $_.FullName -Force -ErrorAction SilentlyContinue
    }
}

# Locate C# Compiler csc.exe in .NET Framework 4.8/v4.0.30319
$frameworkDir = "C:\Windows\Microsoft.NET\Framework64\v4.0.30319"
if (-not (Test-Path $frameworkDir)) {
    $frameworkDir = "C:\Windows\Microsoft.NET\Framework\v4.0.30319"
}
$cscPath = Join-Path $frameworkDir "csc.exe"

if (-not (Test-Path $cscPath)) {
    Write-Error "Could not find csc.exe in Windows .NET Framework directory."
    exit 1
}

Write-Host "Found C# Compiler: $cscPath"
Write-Host "Compiling native ultra-lightweight ZenNotes executable..."

$sourceFiles = Get-ChildItem -Path $sourceDir -Filter "*.cs" |
    Sort-Object Name |
    Select-Object -ExpandProperty FullName

$argsList = @(
    "/target:winexe",
    "/optimize+",
    # A 32-bit WinForms process has lower pointer/runtime overhead and is
    # sufficient for this small desktop utility on both 32-bit and 64-bit Windows.
    "/platform:x86",
    "/codepage:65001",
    "/win32icon:$iconPath",
    # Embed the tray icon too, so the exe runs standalone without app-icon.ico beside it.
    "/resource:$iconPath,ZenNotes.app-icon.ico",
    "/out:$buildExe",
    "/r:$frameworkDir\System.dll",
    "/r:$frameworkDir\System.Core.dll",
    "/r:$frameworkDir\System.Drawing.dll",
    "/r:$frameworkDir\System.Windows.Forms.dll",
    "/r:$frameworkDir\System.Web.Extensions.dll"
) + $sourceFiles

& $cscPath $argsList

if ($LASTEXITCODE -eq 0 -and (Test-Path $buildExe)) {
    if (Test-Path $outputExe) {
        Remove-Item -LiteralPath $outputExe -Force -ErrorAction SilentlyContinue
    }
    Move-Item -LiteralPath $buildExe -Destination $outputExe -Force

    $exeSize = (Get-Item $outputExe).Length / 1KB
    Write-Host "Build Successful!" -ForegroundColor Green
    Write-Host "Executable generated at: $outputExe" -ForegroundColor Cyan
    Write-Host ("File size: {0:N2} KB (Windows-native C# build; no Chromium dependency)" -f $exeSize) -ForegroundColor Green
} else {
    Write-Error "Compilation failed with exit code $LASTEXITCODE"
    exit 1
}
