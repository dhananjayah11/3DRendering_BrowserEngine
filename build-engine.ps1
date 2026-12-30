# Builds Nexus Engine on Windows with Rust's GNU toolchain, using only tools that come with Rust.
# Elsewhere, `cargo build --release -p nexus-app` is enough (after `rustup target add wasm32-unknown-unknown`).
$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Push-Location $PSScriptRoot
try {
    if ((rustc -vV) -match "host: .*-gnu$") {
        $bin = Join-Path (rustc --print sysroot) "lib\rustlib\x86_64-pc-windows-gnu\bin"
        if (-not (Test-Path "$bin\llvm-ar.exe")) { rustup component add llvm-tools }
        # The GNU dlltool needs an assembler that Rust leaves out, and the GNU linker mishandles the result.
        $tools = "$env:LOCALAPPDATA\nexus-build"
        New-Item -ItemType Directory -Force "$tools\lld" | Out-Null
        Copy-Item "$bin\llvm-ar.exe" "$tools\dlltool.exe" -Force
        Copy-Item "$bin\rust-lld.exe" "$tools\lld\ld.exe" -Force
        $env:PATH = "$tools;$env:PATH"
        $env:RUSTFLAGS = "-Clink-arg=-B$($tools -replace '\\', '/')/lld/"
    }
    if ($args.Count) { cargo @args } else { cargo build --release -p nexus-app }
    if (-not $args.Count -and $LASTEXITCODE -eq 0) {
        $viewer = Get-ChildItem target\release\build -Recurse -Filter viewer.html | Where-Object FullName -like "*nexus-app*" | Sort-Object LastWriteTime | Select-Object -Last 1
        Copy-Item $viewer.FullName ..\tests\viewer.html -Force
    }
    exit $LASTEXITCODE
} finally { Pop-Location }
