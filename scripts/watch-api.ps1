$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$ApiDir = Join-Path $RepoRoot "services\api"
$EnvFile = Join-Path $RepoRoot ".env"

$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if ((Test-Path $CargoBin) -and ($env:PATH -notlike "*$CargoBin*")) {
    $env:PATH = "$CargoBin;$env:PATH"
}

try {
    $Host.UI.RawUI.WindowTitle = "Daynook BE (Rust Auto-Reload)"
} catch {}

Set-Location $ApiDir

# Use cargo-watch automatically if available
if (Get-Command cargo-watch -ErrorAction SilentlyContinue) {
    Write-Host "[BE Watch] Dang chay cargo-watch -x run..." -ForegroundColor Cyan
    cargo watch -x run
    exit $LASTEXITCODE
}

function Get-BackendFingerprint {
    $items = @()
    $srcDir = Join-Path $ApiDir "src"
    $migDir = Join-Path $ApiDir "migrations"
    $cargoToml = Join-Path $ApiDir "Cargo.toml"

    if (Test-Path $srcDir) {
        $items += Get-ChildItem -Path $srcDir -Recurse -File -ErrorAction SilentlyContinue
    }
    if (Test-Path $migDir) {
        $items += Get-ChildItem -Path $migDir -Recurse -File -ErrorAction SilentlyContinue
    }
    if (Test-Path $cargoToml) {
        $items += Get-Item -Path $cargoToml -ErrorAction SilentlyContinue
    }
    if (Test-Path $EnvFile) {
        $items += Get-Item -Path $EnvFile -ErrorAction SilentlyContinue
    }

    $lines = $items | Sort-Object FullName | ForEach-Object {
        "$($_.FullName)|$($_.LastWriteTimeUtc.Ticks)|$($_.Length)"
    }
    return ($lines -join "`n")
}

function Stop-BackendProcess($proc) {
    if ($proc -and -not $proc.HasExited) {
        taskkill /PID $proc.Id /T /F *> $null
        try { $proc.WaitForExit(3000) | Out-Null } catch {}
    }
}

Write-Host "============================================================" -ForegroundColor Cyan
Write-Host "  Daynook Backend (Rust Axum) - Tu dong reload khi sua code" -ForegroundColor Cyan
Write-Host "  Theo doi: services/api/src, migrations, Cargo.toml, .env" -ForegroundColor DarkCyan
Write-Host "  API     : http://localhost:8080/api/v1/health" -ForegroundColor Green
Write-Host "  Nhan Ctrl+C de dung Backend." -ForegroundColor Yellow
Write-Host "============================================================" -ForegroundColor Cyan
Write-Host ""

$currentProc = $null
$lastFingerprint = Get-BackendFingerprint

try {
    $currentProc = Start-Process -FilePath "cargo" `
        -ArgumentList "run" `
        -WorkingDirectory $ApiDir `
        -NoNewWindow `
        -PassThru

    while ($true) {
        Start-Sleep -Milliseconds 800
        $nextFingerprint = Get-BackendFingerprint
        if ($nextFingerprint -ne $lastFingerprint) {
            # Short debounce for rapid multi-file saves
            Start-Sleep -Milliseconds 350
            $lastFingerprint = Get-BackendFingerprint

            Write-Host ""
            Write-Host "[BE Watch] Phat hien thay doi code -> dang rebuild & khoi dong lai Backend..." -ForegroundColor Yellow
            Stop-BackendProcess $currentProc

            $currentProc = Start-Process -FilePath "cargo" `
                -ArgumentList "run" `
                -WorkingDirectory $ApiDir `
                -NoNewWindow `
                -PassThru
        }
    }
}
finally {
    Write-Host "`n[BE Watch] Dang dung Backend..." -ForegroundColor Cyan
    Stop-BackendProcess $currentProc
    Write-Host "[BE Watch] Da dung Backend." -ForegroundColor Green
}
