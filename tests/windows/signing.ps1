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
    try {
        ./scripts/check-windows-signature.ps1 -Path $pyd -Version $version
        throw 'The production check accepted a self-signed extension'
    } catch {
        if ($_.Exception.Message -notlike 'Expected a valid embedded Authenticode signature:*') { throw }
        Write-Host 'Production verification rejected the untrusted test certificate.'
    }
    python scripts/check-wheel.py --wheel-dir $work --report "$work/test.json"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Remove-Item -LiteralPath "Cert:\CurrentUser\My\$($cert.Thumbprint)" -DeleteKey
}
