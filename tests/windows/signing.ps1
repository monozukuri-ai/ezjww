param([Parameter(Mandatory)] [string] $WheelDir)

# Exercise the real wheel without service credentials or changes to trusted roots.
$ErrorActionPreference = 'Stop'
$work = New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP 'test-signing')
Copy-Item "$WheelDir/*.whl" $work
$dll = Join-Path $work '_core.dll'
$version = python scripts/windows-wheel.py --wheel-dir $work --extract $dll
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
./scripts/check-windows-signature.ps1 -Path $dll -Version $version -Unsigned

$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=ezjww CI only' `
    -CertStoreLocation 'Cert:\CurrentUser\My' -KeyExportPolicy NonExportable
try {
    $null = Set-AuthenticodeSignature -FilePath $dll -Certificate $cert -HashAlgorithm SHA256
    python scripts/windows-wheel.py --wheel-dir $work --signed $dll
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $wheel = Get-ChildItem "$work/*.whl"
    python -m zipfile -e $wheel.FullName "$work/unpacked"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $pyd = Join-Path $work 'unpacked/ezjww/_core.pyd'
    $signature = Get-AuthenticodeSignature -LiteralPath $pyd
    if ($signature.SignerCertificate.Thumbprint -ne $cert.Thumbprint) {
        throw 'The test signature was lost during wheel packaging'
    }
    $log = Join-Path $work 'rejection.log'
    $report = Join-Path $work 'rejected.json'
    python scripts/check-wheel.py --wheel-dir $work --require-windows-signature --report $report *> $log
    if ($LASTEXITCODE -eq 0 -or (Test-Path $report) -or
        -not (Select-String -Quiet -Path $log -SimpleMatch 'Expected a valid embedded Authenticode signature')) {
        Get-Content $log
        throw 'Expected production verification to reject the test certificate before installation'
    }
    Write-Host 'Production verification rejected the untrusted test certificate.'
    python scripts/check-wheel.py --wheel-dir $work --report "$work/test.json"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $loaded = Get-Content "$work/test.json" -Raw | ConvertFrom-Json
    if ($loaded.extension_sha256 -ne (Get-FileHash $pyd -Algorithm SHA256).Hash) {
        throw 'The installed extension differs from the packaged extension'
    }
} finally {
    Remove-Item -LiteralPath "Cert:\CurrentUser\My\$($cert.Thumbprint)" -DeleteKey
}
