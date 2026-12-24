param(
    [Parameter(Mandatory)] [string] $Path,
    [Parameter(Mandatory)] [string] $Version,
    [switch] $Unsigned
)

$ErrorActionPreference = 'Stop'
$file = Get-Item -LiteralPath $Path
$info = $file.VersionInfo
if ($info.ProductName -cne 'ezjww' -or $info.OriginalFilename -cne '_core.pyd' -or
    $info.ProductVersion -cne $Version -or $info.FileVersion -cne $Version) {
    throw "Unexpected ezjww version resource for $Version in $Path ($info)"
}

$signature = Get-AuthenticodeSignature -LiteralPath $file.FullName
if ($Unsigned) {
    if ($signature.Status -ne 'NotSigned') {
        throw "Expected an unsigned build, got $($signature.Status)"
    }
    return
}
if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode') {
    throw "Expected a valid embedded Authenticode signature: $($signature.StatusMessage)"
}
$publisher = $signature.SignerCertificate.GetNameInfo('SimpleName', $false)
if ($publisher -cne 'SignPath Foundation') {
    throw "Unexpected Windows publisher: $publisher"
}
if ($null -eq $signature.TimeStamperCertificate) {
    throw 'The Authenticode signature is missing a timestamp'
}
[ordered]@{
    status = [string]$signature.Status
    publisher = $publisher
    signer_thumbprint = $signature.SignerCertificate.Thumbprint
    timestamp_thumbprint = $signature.TimeStamperCertificate.Thumbprint
    pyd_sha256 = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
} | ConvertTo-Json -Compress
