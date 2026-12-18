<#
.SYNOPSIS
    Instant Project Manager Telemetry & Readiness Dashboard for Shamata NNUE.
#>
$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")
Set-Location $RepoRoot

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "         SHAMATA NNUE — PROJECT MANAGER DASHBOARD         " -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Crate Version
$cargoToml = Get-Content "Cargo.toml" -Raw
$version = if ($cargoToml -match 'version\s*=\s*"([^"]+)"') { $Matches[1] } else { "unknown" }
Write-Host ("Engine Version : Shamata NNUE v{0}" -f $version)

# 2. Release & Baseline Binaries
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $RepoRoot "target" }
$relExe = Join-Path $targetDir "release\shamata.exe"
if (Test-Path $relExe) {
    $info = Get-Item $relExe
    $mb = [Math]::Round($info.Length / 1MB, 2)
    Write-Host ("Release Binary : READY ({0} MB, built {1})" -f $mb, $info.LastWriteTime.ToString("yyyy-MM-dd HH:mm:ss")) -ForegroundColor Green
} else {
    Write-Host "Release Binary : NOT BUILT YET (run .\tools\dev.ps1 -Action build)" -ForegroundColor Yellow
}

$baseExe = "..\Shamata Chess Engine\release\shamata-0.20.0.exe"
if (Test-Path $baseExe) {
    Write-Host ("Baseline 0.20  : READY ({0})" -f (Resolve-Path $baseExe).Path) -ForegroundColor Green
} else {
    Write-Host ("Baseline 0.20  : MISSING ({0})" -f $baseExe) -ForegroundColor Red
}

$lichessExe = Join-Path $targetDir "release\shamata_lichess.exe"
if (Test-Path $lichessExe) {
    $lInfo = Get-Item $lichessExe
    $lMb = [Math]::Round($lInfo.Length / 1MB, 2)
    Write-Host ("Lichess Binary : READY ({0} MB, built {1})" -f $lMb, $lInfo.LastWriteTime.ToString("yyyy-MM-dd HH:mm:ss")) -ForegroundColor Green
} else {
    Write-Host "Lichess Binary : NOT BUILT (run cargo build --release --features lichess --bin shamata_lichess)" -ForegroundColor Yellow
}

# 3. Environment & Tooling Readiness
$fcCmd = Get-Command "fastchess" -ErrorAction SilentlyContinue
$fcLocal = Join-Path $RepoRoot "tools\fastchess.exe"
if ($fcCmd) {
    Write-Host ("Fastchess      : READY ({0})" -f $fcCmd.Source) -ForegroundColor Green
} elseif (Test-Path $fcLocal) {
    Write-Host ("Fastchess      : READY ({0})" -f $fcLocal) -ForegroundColor Green
} else {
    Write-Host "Fastchess      : MISSING (install fastchess in PATH or tools\fastchess.exe for SPRT)" -ForegroundColor Yellow
}

$epdPath = "tools\openings.epd"
if (Test-Path $epdPath) {
    $epdInfo = Get-Item $epdPath
    if ($epdInfo.Length -gt 5MB) {
        $mb = [Math]::Round($epdInfo.Length / 1MB, 1)
        Write-Host ("Opening Book   : READY ({0} MB in tools\openings.epd)" -f $mb) -ForegroundColor Green
    } else {
        $lines = (Get-Content -Encoding UTF8 $epdPath | Where-Object { $_.Trim() -ne "" }).Count
        if ($lines -lt 500) {
            Write-Host ("Opening Book   : {0} lines in tools\openings.epd (NOTE: add UHO book >= 4000 lines before serious SPRT)" -f $lines) -ForegroundColor Yellow
        } else {
            Write-Host ("Opening Book   : READY ({0} lines in tools\openings.epd)" -f $lines) -ForegroundColor Green
        }
    }
} else {
    Write-Host "Opening Book   : MISSING (tools\openings.epd)" -ForegroundColor Red
}

if (($RepoRoot.Path -match "OneDrive") -and (-not $env:CARGO_TARGET_DIR)) {
    Write-Host "Build Target   : Inside OneDrive (TIP: set CARGO_TARGET_DIR=C:\RustTargets\Shamata-NNUE to avoid sync locks)" -ForegroundColor Yellow
} else {
    Write-Host ("Build Target   : {0}" -f $targetDir) -ForegroundColor Green
}

# 4. Roadmap Progress
if (Test-Path "Docs\ROADMAP.md") {
    Write-Host "`n--- Roadmap Progress (Docs/ROADMAP.md) ---" -ForegroundColor Cyan
    $currentPhase = ""
    $done = 0
    $total = 0
    foreach ($line in Get-Content -Encoding UTF8 "Docs\ROADMAP.md") {
        if ($line -match "^##\s+(.+)$") {
            if ($currentPhase -ne "") {
                Write-Host ("  [{0}/{1}] {2}" -f $done, $total, $currentPhase)
            }
            $currentPhase = $Matches[1]
            $done = 0
            $total = 0
        } elseif ($line -match "^\s*-\s*\[x\]") {
            $done++
            $total++
        } elseif ($line -match "^\s*-\s*\[\s\]") {
            $total++
        }
    }
    if ($currentPhase -ne "") {
        Write-Host ("  [{0}/{1}] {2}" -f $done, $total, $currentPhase)
    }
}

# 5. Latest Benchmark Signature (only rows in Standaard bench section before SIMD-vergelijking)
if (Test-Path "Docs\BENCHMARKS.md") {
    Write-Host "`n--- Latest Canonical Benchmark (Docs/BENCHMARKS.md) ---" -ForegroundColor Cyan
    $benchLines = @()
    foreach ($line in Get-Content -Encoding UTF8 "Docs\BENCHMARKS.md") {
        if ($line -match "^##\s+SIMD-vergelijking") { break }
        if ($line -match "^\|\s*20\d\d-") { $benchLines += $line }
    }
    if ($benchLines.Count -gt 0) {
        Write-Host ("  " + ($benchLines | Select-Object -Last 1))
    }
}

# 6. Latest SPRT / Match Entry
if (Test-Path "Docs\SPRT_LOG.md") {
    Write-Host "`n--- Latest SPRT / Match Log (Docs/SPRT_LOG.md) ---" -ForegroundColor Cyan
    $sprtRows = Get-Content -Encoding UTF8 "Docs\SPRT_LOG.md" | Where-Object { $_ -match "^\|" -and $_ -notmatch "^\|\s*(Date|---)" }
    if ($sprtRows) {
        Write-Host ("  " + ($sprtRows | Select-Object -Last 1))
    }
}

# 7. Active PM Lessons (Self-Learning Memory)
if (Test-Path "Docs\PM_LESSONS.md") {
    Write-Host "`n--- Active PM Lessons (Docs/PM_LESSONS.md) ---" -ForegroundColor Cyan
    $lessons = Get-Content -Encoding UTF8 "Docs\PM_LESSONS.md" | Where-Object { $_ -match "^-\s+\*\*\[L\d+\]" }
    foreach ($l in ($lessons | Select-Object -Last 5)) {
        Write-Host ("  " + $l)
    }
}

Write-Host "==========================================================" -ForegroundColor Cyan
