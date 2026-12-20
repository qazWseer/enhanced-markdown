# Build release artifacts into dist/ (CLI + desktop app + checksums).
# Usage (from the project root):  .\scripts\build-release.ps1
$ErrorActionPreference = "Stop"

$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo build --release --bin emd
if ($LASTEXITCODE -ne 0) { throw "CLI build failed" }

cargo build --release --manifest-path src-tauri\Cargo.toml --features tauri/custom-protocol --features tauri/custom-protocol
if ($LASTEXITCODE -ne 0) { throw "desktop build failed" }

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null

$cliPath = Join-Path $root "target\release\emd.exe"
if (-not (Test-Path $cliPath)) { $cliPath = Join-Path $root "target\release\emd" }
$cli = Get-Item $cliPath
$desktop = Join-Path $root "src-tauri\target\release\enhanced-markdown-desktop.exe"
if (-not (Test-Path $desktop)) { $desktop = Join-Path $root "src-tauri\target\release\enhanced-markdown-desktop" }

Copy-Item $cli.FullName (Join-Path $dist $cli.Name) -Force
Copy-Item $desktop (Join-Path $dist ([IO.Path]::GetFileName($desktop))) -Force

# Optional Tauri installers when the Tauri CLI is available. Signing/autoupdate
# need a certificate and a pubkey+endpoint configured in tauri.conf.json.
if (Get-Command cargo-tauri -ErrorAction SilentlyContinue) {
    cargo tauri build --target x86_64-pc-windows-msvc
    Write-Host "Tauri bundles are under src-tauri\target\release\bundle"
} else {
    Write-Host "note: cargo-tauri not found, skipped installers (install: cargo install tauri-cli --version `"^2`")"
}

$lines = Get-ChildItem $dist -File | ForEach-Object {
    $hash = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $($_.Name)"
}
$lines | Set-Content -Encoding UTF8 (Join-Path $dist "SHA256SUMS.txt")
Write-Host "release ready in dist/:"
Get-ChildItem $dist | ForEach-Object { Write-Host "  $($_.Name) ($($_.Length) bytes)" }
