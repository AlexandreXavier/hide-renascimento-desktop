# Signs one file of HIDE para Windows. Tauri's bundle.windows.signCommand runs it for HIDE.exe,
# the NSIS plugins, the uninstaller and the setup.exe; the release workflow adds that command only
# when the secret WINDOWS_SIGNING exists (.github/workflows/release-pc.yml, docs/release-pc.md).
#
#   pwsh -NoProfile -File crates/hide-tauri/windows/sign.ps1 FILE
#
# WINDOWS_SIGNING is a JSON object whose "service" says how to sign:
#   "test-self-signed"  with the certificate of the runner's own store whose "thumbprint" it gives.
#                       Only the workflow's proof of this hook uses it: it trusts nothing outside
#                       the runner, and the workflow refuses a release whose signature is not
#                       trusted on a clean Windows.
#   any other           not done yet: HIDE 6.0 is unsigned (ADR-0006). A certificate, once bought, adds its branch
#                       here, with the timestamp (RFC 3161, SHA-256), and its credentials to the
#                       same JSON object.
# Never put a certificate or a key in the repository.
param([Parameter(Mandatory)][string] $File)
$ErrorActionPreference = 'Stop'

if (-not $env:WINDOWS_SIGNING) { throw 'WINDOWS_SIGNING is not set' }
$signing = $env:WINDOWS_SIGNING | ConvertFrom-Json

switch ($signing.service) {
  'test-self-signed' {
    $certificate = Get-Item "Cert:\CurrentUser\My\$($signing.thumbprint)"
    $result = Set-AuthenticodeSignature -FilePath $File -Certificate $certificate -HashAlgorithm SHA256
    if ($result.Status -ne 'Valid') { throw "${File}: $($result.Status), $($result.StatusMessage)" }
  }
  default {
    throw "WINDOWS_SIGNING names a service this script cannot sign with yet: '$($signing.service)'"
  }
}
Write-Host "signed $File"
