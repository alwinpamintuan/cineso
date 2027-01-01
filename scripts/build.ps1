$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
$prior = $env:CARGO_ENCODED_RUSTFLAGS
try {
    cargo fmt --all -- --check
    if ($LASTEXITCODE) { throw 'Formatting failed' }
    cargo clippy --locked --release --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw 'Clippy failed' }
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        '-C', 'target-feature=+crt-static',
        "--remap-path-prefix=$root=cineso",
        "--remap-path-prefix=$HOME=build"
    ) -join [char]31
    cargo test --locked --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw 'Tests failed' }
    cargo build --locked --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw 'Build failed' }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $exe = Get-Item (Join-Path $target 'x86_64-pc-windows-msvc/release/cineso.exe')
    $metadata = cargo metadata --locked --format-version 1 --no-deps | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Could not read Cargo metadata' }
    $version = ($metadata.packages | Where-Object Name -eq 'cineso').version
    $info = $exe.VersionInfo
    if ($info.ProductName -cne 'Cineso' -or $info.OriginalFilename -cne 'Cineso.exe' -or
        $info.ProductVersion -ne $version -or $info.FileVersion -ne $version) {
        throw 'Windows name or version does not match the Cineso package'
    }
    $exe
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $prior
    Pop-Location
}
