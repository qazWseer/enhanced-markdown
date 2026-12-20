# Build the documentation site: manual pages from docs-src/*.md plus one
# generated page per tag (schemas + descriptions + live examples from code).
# Usage (from the project root):  .\scripts\build-docs.ps1
$ErrorActionPreference = "Stop"

$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo build --release --bin emd
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$emd = Join-Path $root "target\release\emd.exe"
if (-not (Test-Path $emd)) { $emd = Join-Path $root "target\release\emd" }

# One command does everything: pages, per-tag pages, navigation, search index.
& $emd docs docs-src docs --clean
if ($LASTEXITCODE -ne 0) { throw "emd docs failed" }
Write-Host "documentation site ready: docs\index.html"
