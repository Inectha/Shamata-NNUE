<#
.SYNOPSIS
    Verifies SHA-256 integrity of tracked/external Shamata NNUE weight files.
    Supports offline cache override via $env:SHAMATA_NET_CACHE (no Git LFS required).
#>
param(
    [string]$NetFile = "",
    [string]$ShaFile = "",
    [string]$DownloadUrl = ""
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$manifestPath = Join-Path $RepoRoot "nets\manifest.json"
if ((-not $NetFile) -or (-not $ShaFile)) {
    if (Test-Path $manifestPath) {
        $manifest = Get-Content -Raw $manifestPath | ConvertFrom-Json
        if (-not $NetFile) { $NetFile = "nets\$($manifest.filename)" }
        if (-not $ShaFile) { $ShaFile = "nets\$($manifest.filename).sha256" }
    } else {
        if (-not $NetFile) { $NetFile = "nets\gen13_v2.nnue" }
        if (-not $ShaFile) { $ShaFile = "nets\gen13_v2.nnue.sha256" }
    }
}
$netPath = Join-Path $RepoRoot $NetFile
$shaPath = Join-Path $RepoRoot $ShaFile

if (Test-Path $shaPath) {
    $expected = ((Get-Content -Raw $shaPath).Trim() -split "\s+")[0].ToUpperInvariant()
} elseif (Test-Path $manifestPath) {
    $manifest = Get-Content -Raw $manifestPath | ConvertFrom-Json
    $expected = "$($manifest.sha256)".Trim().ToUpperInvariant()
} else {
    throw "Missing checksum sidecar: $shaPath"
}
if ($expected -notmatch "^[0-9A-F]{64}$") {
    throw "Invalid SHA-256 format in $shaPath : $expected"
}

if (-not (Test-Path $netPath)) {
    $fileName = Split-Path -Leaf $netPath
    if ($env:SHAMATA_NET_CACHE) {
        $cached = Join-Path $env:SHAMATA_NET_CACHE $fileName
        if (Test-Path $cached) {
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $netPath) | Out-Null
            Copy-Item -Force $cached $netPath
            Write-Host "Copied $fileName from SHAMATA_NET_CACHE" -ForegroundColor Cyan
        }
    }
    if (-not (Test-Path $netPath) -and $DownloadUrl) {
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $netPath) | Out-Null
        Write-Host "Downloading $fileName from $DownloadUrl ..." -ForegroundColor Cyan
        Invoke-WebRequest -Uri $DownloadUrl -OutFile $netPath -UseBasicParsing
    }
    if (-not (Test-Path $netPath)) {
        throw "Network file not found: $netPath (set SHAMATA_NET_CACHE or pass -DownloadUrl)"
    }
}

$actual = (Get-FileHash -Algorithm SHA256 $netPath).Hash.ToUpperInvariant()
if ($actual -ne $expected) {
    throw "SHA-256 mismatch for $NetFile! Expected=$expected Actual=$actual"
}

Write-Host "Verified $NetFile (SHA-256: $actual)" -ForegroundColor Green
