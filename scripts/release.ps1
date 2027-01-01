# Prepare the two GitHub release assets locally. This script does not publish.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $metadata = cargo metadata --locked --format-version 1 --no-deps | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata.' }
    $version = ($metadata.packages | Where-Object Name -eq 'cineso').version
    if ($version -cnotmatch '^\d+\.\d+\.\d+$') { throw 'A stable version is required.' }
    $keyName = 'Cineso.Desktop.ReleaseSigning.P256.v1'
    $key = [Security.Cryptography.CngKey]::Open($keyName)
    try {
        $pub = [Convert]::ToHexString($key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob))
        if ($pub -ne (Get-Content -Raw -LiteralPath resources/update-public.hex).Trim()) { throw 'Wrong release signing key.' }
        & (Join-Path $PSScriptRoot "build.ps1")
        $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
        $binary = Join-Path $target 'x86_64-pc-windows-msvc/release/cineso.exe'
        $dest = Join-Path $root "dist/v$version"
        New-Item -ItemType Directory -Path $dest -Force | Out-Null
        $app = Join-Path $dest 'Cineso.exe'
        Copy-Item -LiteralPath $binary -Destination $app
        $size = (Get-Item -LiteralPath $app).Length
        $digest = (Get-FileHash -Algorithm SHA256 -LiteralPath $app).Hash.ToLowerInvariant()
        $lf = [char]10
        $message = "Cineso Windows x64$lf$version$lf$size$lf$digest$lf"
        $signer = [Security.Cryptography.ECDsaCng]::new($key)
        try {
            $bytes = [Text.Encoding]::UTF8.GetBytes($message)
            $signature = $signer.SignData($bytes,[Security.Cryptography.HashAlgorithmName]::SHA256)
            if (!$signer.VerifyData($bytes,$signature,[Security.Cryptography.HashAlgorithmName]::SHA256)) {
                throw 'Signature verification failed.'
            }
            $manifest = [ordered]@{version=$version;size=$size;sha256=$digest;signature=[Convert]::ToHexString($signature)}
            $manifest | ConvertTo-Json -Compress | Set-Content -Encoding utf8NoBOM -LiteralPath (Join-Path $dest 'Cineso.update.json')
        } finally {
            $signer.Dispose()
        }
        Write-Output "Signed release assets ready in $dest"
    } finally {
        $key.Dispose()
    }
} finally {
    Pop-Location
}
