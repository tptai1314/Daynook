param(
    [switch]$SkipDocker,
    [switch]$Split,
    [switch]$Inline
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
        Write-Host "[Daynook] Docker Desktop chua chay. Hay mo Docker Desktop roi chay lai .\dev.ps1 (hoac chay .\dev.ps1 -SkipDocker neu dung Supabase/PostgreSQL san co)." -ForegroundColor Red
        exit 1
    }

    docker compose --env-file $EnvFile -f (Join-Path $RepoRoot "infra\docker\docker-compose.yml") up -d
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[Daynook] Khoi dong Docker Compose that bai." -ForegroundColor Red
        exit $LASTEXITCODE
    }
}

$WatchApiScript = Join-Path $RepoRoot "scripts\watch-api.ps1"
$WebDir = Join-Path $RepoRoot "apps\web"

# 3. Single-console fallback when -Inline is explicitly requested
if ($Inline) {
    Write-Host ""
    Write-Host "============================================================" -ForegroundColor Green
    Write-Host "  Daynook (Inline Mode - BE Auto-Reload + FE Hot-Reload)" -ForegroundColor Green
    Write-Host "  - Frontend Web : http://localhost:3000" -ForegroundColor Green
    Write-Host "  - Backend API  : http://localhost:8080/api/v1/health" -ForegroundColor Green
    Write-Host "  Nhan Ctrl+C de dung ca Backend va Frontend." -ForegroundColor Yellow
    Write-Host "============================================================" -ForegroundColor Green
    Write-Host ""

    $apiProc = $null
    $webProc = $null
    try {
        $apiProc = Start-Process -FilePath "powershell.exe" `
            -ArgumentList "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $WatchApiScript `
            -WorkingDirectory $RepoRoot `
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
    exit 0
}

# 4. Find Windows Terminal (wt.exe) for tabbed / split-pane BE & FE view
$WtExe = $null
$wtCmd = Get-Command wt.exe -ErrorAction SilentlyContinue
if ($wtCmd) {
    $WtExe = $wtCmd.Source
} else {
    $wtCandidate = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps\wt.exe"
    if (Test-Path $wtCandidate) {
        $WtExe = $wtCandidate
    }
}

$feCmd = "`$Host.UI.RawUI.WindowTitle = 'Daynook FE (Next.js)'; Write-Host '=== Daynook Frontend (Next.js Turbopack Hot-Reload) ===' -ForegroundColor Green; Write-Host 'Web UI: http://localhost:3000' -ForegroundColor Cyan; pnpm dev"

if ($WtExe) {
    if ($Split) {
        Write-Host "[Daynook] Dang mo Windows Terminal chia doi 2 khung (BE trai | FE phai)..." -ForegroundColor Green
        $wtArgs = @(
            "new-tab", "--title", "Daynook BE & FE", "-d", $RepoRoot,
            "powershell.exe", "-NoExit", "-ExecutionPolicy", "Bypass", "-File", $WatchApiScript,
            ";",
            "split-pane", "-V", "--title", "Daynook FE (Next.js)", "-d", $WebDir,
            "powershell.exe", "-NoExit", "-ExecutionPolicy", "Bypass", "-Command", $feCmd
        )
    } else {
        Write-Host "[Daynook] Dang mo Windows Terminal voi 2 tab rieng: [Daynook BE] & [Daynook FE]..." -ForegroundColor Green
        $wtArgs = @(
            "new-tab", "--title", "Daynook BE (Rust)", "-d", $RepoRoot,
            "powershell.exe", "-NoExit", "-ExecutionPolicy", "Bypass", "-File", $WatchApiScript,
            ";",
            "new-tab", "--title", "Daynook FE (Next.js)", "-d", $WebDir,
            "powershell.exe", "-NoExit", "-ExecutionPolicy", "Bypass", "-Command", $feCmd
        )
    }

    & $WtExe @wtArgs
} else {
    Write-Host "[Daynook] Dang mo 2 cua so PowerShell rieng cho Backend (BE) va Frontend (FE)..." -ForegroundColor Green
    Start-Process -FilePath "powershell.exe" `
        -ArgumentList "-NoExit", "-ExecutionPolicy", "Bypass", "-File", $WatchApiScript `
        -WorkingDirectory $RepoRoot

    Start-Process -FilePath "powershell.exe" `
        -ArgumentList "-NoExit", "-ExecutionPolicy", "Bypass", "-Command", $feCmd `
        -WorkingDirectory $WebDir
}

Write-Host ""
Write-Host "  - Frontend Web : http://localhost:3000 (Hot-Reload)" -ForegroundColor Cyan
Write-Host "  - Backend API  : http://localhost:8080/api/v1/health (Auto-Reload)" -ForegroundColor Cyan
if (-not $SkipDocker) {
    Write-Host "  - Mailpit UI   : http://localhost:8025" -ForegroundColor Cyan
}
