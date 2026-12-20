# Build the single-file browser playground (playground.html).
# End users need nothing installed: the Rust core is compiled to WebAssembly
# and inlined (base64) into one HTML file. Building it needs Rust + the
# wasm32 target and downloads the matching wasm-bindgen CLI once.
# Usage (from the project root):  .\scripts\build-playground.ps1
$ErrorActionPreference = "Stop"

$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

rustup target add wasm32-unknown-unknown
if ($LASTEXITCODE -ne 0) { throw "rustup target add failed" }

cargo build --release --target wasm32-unknown-unknown --manifest-path wasm-playground\Cargo.toml
if ($LASTEXITCODE -ne 0) { throw "wasm build failed" }

# --- matching wasm-bindgen CLI (version from the playground lockfile) -----
$lock = Get-Content (Join-Path $root "wasm-playground\Cargo.lock") -Raw
$m = [regex]::Match($lock, 'name = "wasm-bindgen"\s+version = "([^"]+)"')
if (-not $m.Success) { throw "cannot find wasm-bindgen version in Cargo.lock" }
$bindgenVersion = $m.Groups[1].Value

$toolsRoot = Join-Path $env:LOCALAPPDATA "emd-tools"
$bindgenExe = Join-Path $toolsRoot "wasm-bindgen-$bindgenVersion-x86_64-pc-windows-msvc\wasm-bindgen.exe"
if (-not (Test-Path $bindgenExe)) {
    New-Item -ItemType Directory -Force $toolsRoot | Out-Null
    $tar = Join-Path $toolsRoot "wasm-bindgen-$bindgenVersion-x86_64-pc-windows-msvc.tar.gz"
    $url = "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$bindgenVersion/wasm-bindgen-$bindgenVersion-x86_64-pc-windows-msvc.tar.gz"
    Write-Host "downloading wasm-bindgen $bindgenVersion ..."
    Invoke-WebRequest $url -OutFile $tar
    tar -xzf $tar -C $toolsRoot
    if ($LASTEXITCODE -ne 0) { throw "cannot unpack wasm-bindgen CLI" }
}

$buildDir = Join-Path $env:TEMP "emd-playground-build"
New-Item -ItemType Directory -Force $buildDir | Out-Null
$wasmPath = Join-Path $root "wasm-playground\target\wasm32-unknown-unknown\release\emd_wasm.wasm"
& $bindgenExe --target web --no-typescript --out-dir $buildDir $wasmPath
if ($LASTEXITCODE -ne 0) { throw "wasm-bindgen failed" }

# --- assemble the single file ---------------------------------------------
$template = Get-Content (Join-Path $root "playground-src\playground.html") -Raw -Encoding UTF8
$glue = Get-Content (Join-Path $buildDir "emd_wasm.js") -Raw -Encoding UTF8
$coreCss = Get-Content (Join-Path $root "assets\style.css") -Raw -Encoding UTF8
$coreJs = Get-Content (Join-Path $root "assets\script.js") -Raw -Encoding UTF8
$processedWasm = Join-Path $buildDir "emd_wasm_bg.wasm"
$wasmB64 = [Convert]::ToBase64String([IO.File]::ReadAllBytes($processedWasm))

$html = $template.Replace("/*__EMD_CORE_CSS__*/", $coreCss)
$html = $html.Replace("/*__EMD_CORE_JS__*/", $coreJs)
$html = $html.Replace("/*__EMD_WASM_GLUE__*/", $glue)
$html = $html.Replace("__EMD_WASM_BASE64__", $wasmB64)
if ($html.Contains("__EMD_CORE_CSS__") -or $html.Contains("__EMD_CORE_JS__") -or $html.Contains("__EMD_WASM_GLUE__") -or $html.Contains("__EMD_WASM_BASE64__")) {
    throw "some playground placeholders were not replaced"
}

$outPath = Join-Path $root "playground.html"
[IO.File]::WriteAllText($outPath, $html, (New-Object Text.UTF8Encoding($false)))
Write-Host "playground ready: playground.html ($([Math]::Round((Get-Item $outPath).Length / 1MB, 2)) MB, one file, no install needed)"
