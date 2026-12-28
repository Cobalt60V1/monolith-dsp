$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

$toml = Get-Content ".\Cargo.toml" -Raw
if ($toml -match 'version\s*=\s*"([^"]+)"') { $ver = $Matches[1] } else { $ver = "0.1.0" }
Write-Host "=== MONOLITH DSP BUILD v$ver ===" -ForegroundColor Cyan

Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force -Path ".\assets", ".\dist" | Out-Null
$bmp = New-Object System.Drawing.Bitmap(32, 32)
$black = [System.Drawing.Color]::FromArgb(255, 0, 0, 0)
$white = [System.Drawing.Color]::FromArgb(255, 255, 255, 255)
$red   = [System.Drawing.Color]::FromArgb(255, 255, 18, 26)
for ($y = 0; $y -lt 32; $y++) {
    for ($x = 0; $x -lt 32; $x++) {
        $border = ($x -le 1 -or $x -ge 30 -or $y -le 1 -or $y -ge 30)
        $c1 = ($x -ge 6 -and $x -le 9 -and $y -ge 12 -and $y -le 24)
        $c2 = ($x -ge 14 -and $x -le 17 -and $y -ge 7 -and $y -le 24)
        $c3 = ($x -ge 22 -and $x -le 25 -and $y -ge 15 -and $y -le 24)
        $dot = ($x -ge 21 -and $x -le 25 -and $y -ge 6 -and $y -le 10)
        if ($border -or $c1 -or $c2 -or $c3) { $bmp.SetPixel($x, $y, $white) }
        elseif ($dot) { $bmp.SetPixel($x, $y, $red) }
        else { $bmp.SetPixel($x, $y, $black) }
    }
}
$ms = New-Object System.IO.MemoryStream
$bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
$png = $ms.ToArray()
$bmp.Dispose(); $ms.Dispose()
$hdr = [byte[]]@(0,0,1,0,1,0, 32,32,0,0,1,0,32,0) + [BitConverter]::GetBytes([uint32]$png.Length) + [byte[]]@(22,0,0,0)
[System.IO.File]::WriteAllBytes((Join-Path $root "assets\icon.ico"), ($hdr + $png))
Write-Host "OK: assets\icon.ico"

cargo build --release -p monolith-app
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$portableExe = ".\dist\MonolithDSP-v$ver-Portable.exe"
Copy-Item ".\target\release\monolith-app.exe" $portableExe -Force
Write-Host "OK: $portableExe" -ForegroundColor Green

$isccCandidates = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
)
$iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    $cmd = Get-Command iscc.exe -ErrorAction SilentlyContinue
    if ($cmd) { $iscc = $cmd.Source }
}

if ($iscc) {
    & $iscc "/DAppVersion=$ver" ".\installer\MonolithDSP.iss"
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
    Write-Host "ГОТОВО: dist\MonolithDSP-Setup-v$ver.exe" -ForegroundColor Green
} else {
    Write-Warning "Inno Setup 6 не найден. Установи: winget install JRSoftware.InnoSetup"
    Write-Warning "Затем снова запусти: powershell -ExecutionPolicy Bypass -File .\build_installer.ps1"
}