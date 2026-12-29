param(
    [string]$Exe = (Join-Path $PSScriptRoot 'target/release/pinpoint.exe'),
    [string]$Thumbprint = $env:PINPOINT_SIGNING_THUMBPRINT
)
$ErrorActionPreference = 'Stop'
$file = Get-Item -LiteralPath $Exe
if ($file.VersionInfo.ProductName -ne 'Pinpoint') { throw 'Expected a Pinpoint executable with embedded version information.' }
$thumbprint = "$Thumbprint" -replace '\s', ''
if ($thumbprint -notmatch '^[a-fA-F0-9]{40}$') {
    throw 'Set PINPOINT_SIGNING_THUMBPRINT to your code-signing certificate thumbprint.'
}
$certificate = Get-ChildItem Cert:\CurrentUser\My,Cert:\LocalMachine\My -CodeSigningCert |
    Where-Object { $_.Thumbprint -eq $thumbprint -and $_.HasPrivateKey -and $_.NotBefore -le (Get-Date) -and $_.NotAfter -gt (Get-Date) } |
    Select-Object -First 1
if (!$certificate) { throw 'No matching valid code-signing certificate with a private key was found.' }
$tool = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
if (!$tool) {
    $tool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (!$tool) { throw 'Install Windows SDK Signing Tools.' }
$storeArgs = @()
if ($certificate.PSParentPath -like '*LocalMachine*') { $storeArgs += '/sm' }
$temp = Join-Path $file.DirectoryName "Pinpoint-$([guid]::NewGuid()).exe"
try {
    Copy-Item -LiteralPath $file.FullName -Destination $temp
    & $tool sign @storeArgs /sha1 $thumbprint /fd SHA256 /tr 'http://timestamp.digicert.com' /td SHA256 $temp
    if ($LASTEXITCODE) { throw 'Signing or timestamping failed.' }
    & $tool verify /pa /tw $temp
    if ($LASTEXITCODE) { throw 'Authenticode verification failed.' }
    $signature = Get-AuthenticodeSignature -LiteralPath $temp
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $thumbprint -or !$signature.TimeStamperCertificate) {
        throw 'The verified signature, expected publisher or timestamp is missing.'
    }
    [IO.File]::Replace($temp, $file.FullName, [NullString]::Value)
} finally {
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp }
}
