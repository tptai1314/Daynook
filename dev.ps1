param(
    [switch]$SkipDocker
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $RepoRoot

# Ensure Cargo is on PATH even in terminals opened before rustup installation
$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if ((Test-Path $CargoBin) -and ($env:PATH -notlike "*$CargoBin*")) {
    $env:PATH = "$CargoBin;$env:PATH"
}

# 1. Ensure .env exists
$EnvFile = Join-Path $RepoRoot ".env"
$EnvExample = Join-Path $RepoRoot ".env.example"
if (-not (Test-Path $EnvFile)) {
    Copy-Item $EnvExample $EnvFile
    Write-Host "[Daynook] Da tao .env tu .env.example. Hay kiem tra lai gia tri trong .env neu can." -ForegroundColor Yellow
}

# 2. Start PostgreSQL + Mailpit via Docker Compose (unless -SkipDocker)
if (-not $SkipDocker) {
    Write-Host "[Daynook] Dang khoi dong PostgreSQL & Mailpit bang Docker Compose..." -ForegroundColor Cyan
    docker info *> $null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[Daynook] Docker Desktop chua chay. Hay mo Docker Desktop roi chay lai .\dev.ps1 (hoac chay .\dev.ps1 -SkipDocker neu dung PostgreSQL cai san)." -ForegroundColor Red
        exit 1
    }

    docker compose --env-file $EnvFile -f (Join-Path $RepoRoot "infra\docker\docker-compose.yml") up -d
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[Daynook] Khoi dong Docker Compose that bai." -ForegroundColor Red
        exit $LASTEXITCODE
    }
}

# 3. Start Backend (Rust Axum) & Frontend (Next.js) together
$ApiDir = Join-Path $RepoRoot "services\api"
$WebDir = Join-Path $RepoRoot "apps\web"

Write-Host ""
Write-Host "============================================================" -ForegroundColor Green
Write-Host "  Daynook dang khoi dong toan bo he thong:" -ForegroundColor Green
Write-Host "  - Frontend Web : http://localhost:3000" -ForegroundColor Green
Write-Host "  - Backend API  : http://localhost:8080/api/v1/health" -ForegroundColor Green
Write-Host "  - Mailpit UI   : http://localhost:8025" -ForegroundColor Green
Write-Host "  Nhan Ctrl+C de dung ca Backend va Frontend." -ForegroundColor Yellow
Write-Host "============================================================" -ForegroundColor Green
Write-Host ""

$apiProc = $null
$webProc = $null

try {
    $apiProc = Start-Process -FilePath "cargo" `
        -ArgumentList "run" `
        -WorkingDirectory $ApiDir `
        -NoNewWindow `
        -PassThru

    $webProc = Start-Process -FilePath "cmd.exe" `
        -ArgumentList "/c", "pnpm dev" `
        -WorkingDirectory $WebDir `
        -NoNewWindow `
        -PassThru

    while (-not $apiProc.HasExited -and -not $webProc.HasExited) {
        Start-Sleep -Milliseconds 500
    }

    if ($apiProc.HasExited) {
        Write-Host "[Daynook] Backend da dung (exit code: $($apiProc.ExitCode))." -ForegroundColor Yellow
    }
    if ($webProc.HasExited) {
        Write-Host "[Daynook] Frontend da dung (exit code: $($webProc.ExitCode))." -ForegroundColor Yellow
    }
}
finally {
    Write-Host "`n[Daynook] Dang dung Backend va Frontend..." -ForegroundColor Cyan
    if ($apiProc -and -not $apiProc.HasExited) {
        taskkill /PID $apiProc.Id /T /F *> $null
    }
    if ($webProc -and -not $webProc.HasExited) {
        taskkill /PID $webProc.Id /T /F *> $null
    }
    Write-Host "[Daynook] Da dung sach cac tien trinh." -ForegroundColor Green
}
