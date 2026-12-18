<#
.SYNOPSIS
    Bumps Shamata NNUE version in Cargo.toml, syncs Cargo.lock, commits, and tags.
.EXAMPLE
    .\tools\bump_version.ps1 -Version 0.1.0-rc.2
    .\tools\bump_version.ps1 -Version 0.1.0 -Push
#>
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+(-(rc|alpha|beta|pre|dev)\.\d+)?$')]
    [string]$Version,
    [switch]$NoTag,
    [switch]$Push,
    [string]$Git = "git"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

function Resolve-Git {
    $cmd = Get-Command $Git -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $ghd = Get-ChildItem "$env:LOCALAPPDATA\GitHubDesktop\app-*\resources\app\git\cmd\git.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1
    if ($ghd) { return $ghd.FullName }
    throw "git executable not found. Add git to PATH or pass -Git <path>."
}

$GitExe = Resolve-Git
$Tag = "v$Version"

Write-Host "=== Updating Cargo.toml to version $Version ===" -ForegroundColor Cyan
$cargoPath = Join-Path $RepoRoot "Cargo.toml"
$content = Get-Content -Path $cargoPath -Raw
$updated = [regex]::Replace($content, '(?m)^version\s*=\s*"[^"]+"', "version = `"$Version`"", 1)
if ($updated -eq $content) {
    throw "No version change applied (already $Version or version line not found)."
}
Set-Content -Path $cargoPath -Value $updated -NoNewline

Write-Host "=== Updating Cargo.lock ===" -ForegroundColor Cyan
cargo check --offline | Out-Null
if ($LASTEXITCODE -ne 0) {
    cargo check | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "cargo check failed after version bump" }
}

Write-Host "=== Staging and committing ===" -ForegroundColor Cyan
& $GitExe add Cargo.toml Cargo.lock
& $GitExe commit -m "chore(release): bump version to $Tag"
if ($LASTEXITCODE -ne 0) { throw "git commit failed" }

if (-not $NoTag) {
    Write-Host "=== Creating annotated tag $Tag ===" -ForegroundColor Cyan
    & $GitExe tag -a $Tag -m "Shamata NNUE $Tag"
    if ($LASTEXITCODE -ne 0) { throw "git tag failed" }
}

if ($Push) {
    Write-Host "=== Pushing main and tags to origin ===" -ForegroundColor Cyan
    & $GitExe push origin main
    if ($LASTEXITCODE -ne 0) { throw "git push origin main failed" }
    if (-not $NoTag) {
        & $GitExe push origin $Tag
        if ($LASTEXITCODE -ne 0) { throw "git push origin $Tag failed" }
    }
}

Write-Host "Done! Version is now $Version (tag: $Tag)." -ForegroundColor Green
