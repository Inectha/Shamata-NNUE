<#
.SYNOPSIS
    Developer & quality-gate workflow script for Shamata NNUE.
.EXAMPLE
    .\tools\dev.ps1 -Action audit
    .\tools\dev.ps1 -Action test
    .\tools\dev.ps1 -Action bench
    .\tools\dev.ps1 -Action match -Games 20 -BaseSec 5 -IncSec 0.05
    .\tools\dev.ps1 -Action sprt -Concurrency 4
#>
param(
    [ValidateSet("check", "audit", "test", "build", "bench", "match", "sprt", "all")]
    [string]$Action = "audit",
    [int]$BenchDepth = 9,
    [int]$BenchThreads = 1,
    [int]$Games = 20,
    [double]$BaseSec = 5.0,
    [double]$IncSec = 0.05,
    [int]$Concurrency = 4,
    [string]$Baseline = "..\Shamata Chess Engine\release\shamata-0.20.0.exe",
    [string]$Openings = "tools\openings.epd",
    [string]$EvalFile = "",
    [string]$Fastchess = "fastchess",
    [switch]$Offline
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

$CargoExtra = @()
if ($Offline) { $CargoExtra += "--offline" }

function Invoke-Checks {
    Write-Host "`n=== [0] Verifying embedded NNUE SHA-256 integrity ===" -ForegroundColor Cyan
    & (Join-Path $PSScriptRoot "verify_or_fetch_net.ps1")

    Write-Host "`n=== [1] Checking formatting (cargo fmt --check) ===" -ForegroundColor Cyan
    cargo fmt --check
    if ($LASTEXITCODE -ne 0) { throw "cargo fmt --check failed (run 'cargo fmt')" }

    Write-Host "`n=== [2] Running strict lints (cargo clippy --all-targets -- -D warnings) ===" -ForegroundColor Cyan
    cargo clippy @CargoExtra --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "cargo clippy failed" }
}

function Invoke-Tests {
    Write-Host "`n=== [3] Running test suite (cargo test) ===" -ForegroundColor Cyan
    cargo test @CargoExtra
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
}

function Invoke-Build {
    Write-Host "`n=== [4] Building optimized release binary ===" -ForegroundColor Cyan
    cargo build @CargoExtra --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }
}

function Invoke-Bench {
    Invoke-Build
    $exe = Join-Path $RepoRoot "target\release\shamata.exe"
    if ($env:CARGO_TARGET_DIR) {
        $exe = Join-Path $env:CARGO_TARGET_DIR "release\shamata.exe"
    }

    Write-Host "`n=== [5] Verifying UCI handshake & SHAMATA_JSON v2 contract ===" -ForegroundColor Cyan
    $uciOut = "uci`nisready`nquit" | & $exe
    $idLine = $uciOut | Select-String "^id name Shamata NNUE "
    $capLine = $uciOut | Select-String "^info string Shamata Capabilities schema_version=2 "
    $okLine = $uciOut | Select-String "^uciok$"
    if (-not $idLine -or -not $capLine -or ($capLine -notmatch "chess960=true") -or -not $okLine) {
        throw "UCI handshake/capability verification failed: $($uciOut -join '; ')"
    }
    $sjOut = "uci`nsetoption name BroadcastJson value true`nisready`nposition startpos`ngo depth 4" | & $exe
    $jsonLine = $sjOut | Where-Object { $_ -like "info string SHAMATA_JSON *" } | Select-Object -Last 1
    if (-not $jsonLine) { throw "SHAMATA_JSON v2 smoke check returned no JSON line" }
    $p = $jsonLine.Substring("info string SHAMATA_JSON ".Length) | ConvertFrom-Json
    if ($p.schema_version -ne 2 -or $p.sharpness_tier -notin @("calm", "balanced", "sharp", "critical") -or $null -eq $p.piece_eval -or $p.candidates.Count -lt 1 -or $p.candidates[0].risk_tier -notin @("solid", "manageable", "risky", "tightrope")) {
        throw "SHAMATA_JSON v2 schema validation failed: $jsonLine"
    }
    Write-Host "UCI + SHAMATA_JSON v2 verified: $idLine | $capLine" -ForegroundColor Green

    Write-Host "`n=== [6] Running canonical 32-FEN bench (depth=$BenchDepth, threads=$BenchThreads) ===" -ForegroundColor Cyan
    & $exe bench $BenchDepth $BenchThreads
    if ($LASTEXITCODE -ne 0) { throw "bench failed" }
}

function Resolve-Fastchess {
    $cmd = Get-Command $Fastchess -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $local = Join-Path $RepoRoot "tools\fastchess.exe"
    if (Test-Path $local) { return $local }
    throw "fastchess not found in PATH or tools\fastchess.exe. Install fastchess or pass -Fastchess <path>."
}

function Invoke-Fastchess([bool]$UseSprt) {
    Invoke-Build
    $fc = Resolve-Fastchess
    $newExe = Join-Path $RepoRoot "target\release\shamata.exe"
    if ($env:CARGO_TARGET_DIR) {
        $newExe = Join-Path $env:CARGO_TARGET_DIR "release\shamata.exe"
    }
    $baseExe = (Resolve-Path $Baseline).Path
    $bookPath = (Resolve-Path $Openings).Path
    $tc = "{0:0.##}+{1:0.##}" -f $BaseSec, $IncSec

    # Explicitly disable TelemetryLog on both sides to guarantee lock-free parallel SPRT
    $eng1Opts = @("cmd=$newExe", "name=Shamata-NNUE-1.0.0", "option.TelemetryLog=<empty>")
    $eng2Opts = @("cmd=$baseExe", "name=Shamata-0.20.0", "option.TelemetryLog=<empty>")
    if ($EvalFile -and $EvalFile.Trim().Length -gt 0) {
        $evalResolved = (Resolve-Path $EvalFile).Path
        $eng1Opts += "option.EvalFile=$evalResolved"
        if ([System.IO.Path]::GetFileName($baseExe) -notmatch "0\.20\.0") {
            $eng2Opts += "option.EvalFile=$evalResolved"
        }
    }
    $args = @(
        "-engine"
    ) + $eng1Opts + @(
        "-engine"
    ) + $eng2Opts + @(
        "-each", "tc=$tc", "option.Hash=16", "option.Threads=1",
        "-openings", "file=$bookPath", "format=epd", "order=random",
        "-concurrency", "$Concurrency",
        "-recover"
    )

    if ($UseSprt) {
        $args += @("-rounds", "1000", "-games", "2", "-sprt", "elo0=0", "elo1=10", "alpha=0.05", "beta=0.05")
        Write-Host "`n=== Running fastchess SPRT vs $baseExe ($tc, concurrency=$Concurrency) ===" -ForegroundColor Cyan
    } else {
        $rounds = [Math]::Max(1, [Math]::Ceiling($Games / 2.0))
        $args += @("-rounds", "$rounds", "-games", "2")
        Write-Host "`n=== Running fastchess match ($Games games, $tc) vs $baseExe ===" -ForegroundColor Cyan
    }

    & $fc @args
    if ($LASTEXITCODE -ne 0) { throw "fastchess exited with code $LASTEXITCODE" }
}

switch ($Action) {
    "check" { Invoke-Checks }
    "test"  { Invoke-Tests }
    "build" { Invoke-Build }
    "bench" { Invoke-Bench }
    "audit" {
        Invoke-Checks
        Invoke-Tests
        Invoke-Bench
    }
    "match" { Invoke-Fastchess -UseSprt $false }
    "sprt"  { Invoke-Fastchess -UseSprt $true }
    "all"   {
        Invoke-Checks
        Invoke-Tests
        Invoke-Bench
        Invoke-Fastchess -UseSprt $false
    }
}
