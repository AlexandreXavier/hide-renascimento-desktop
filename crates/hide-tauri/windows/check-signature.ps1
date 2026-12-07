# Whether a setup.exe of HIDE para Windows and the HIDE.exe inside it carry a signature this Windows
# trusts, made with the certificate whose thumbprint is given, if one is. The release workflow runs
# it after signing (#34, #35). The HIDE.exe is taken out of the installer with 7-Zip, which reads
# NSIS installers, so what is checked is what the installer installs.
#
#   pwsh -NoProfile -File crates/hide-tauri/windows/check-signature.ps1 SETUP.EXE [THUMBPRINT]
param(
  [Parameter(Mandatory)][string] $Setup,
  [string] $Thumbprint
)
$ErrorActionPreference = 'Stop'

$inside = Join-Path ([IO.Path]::GetTempPath()) "hide-signature-$PID"
Remove-Item -Recurse -Force $inside -ErrorAction SilentlyContinue
& 7z x -y "-o$inside" $Setup | Out-Null
if ($LASTEXITCODE -ne 0) { throw "7-Zip could not read $Setup" }
$exe = Get-ChildItem $inside -Recurse -Filter HIDE.exe | Select-Object -First 1
if (-not $exe) { throw "no HIDE.exe in $Setup" }

foreach ($file in (Resolve-Path $Setup).Path, $exe.FullName) {
  $signature = Get-AuthenticodeSignature $file
  Write-Host "${file}: $($signature.Status), $($signature.SignerCertificate.Subject)"
  if ($signature.Status -ne 'Valid') { throw "$file is not validly signed" }
  if ($Thumbprint -and $signature.SignerCertificate.Thumbprint -ne $Thumbprint) {
    throw "$file is signed with another certificate"
  }
}
Remove-Item -Recurse -Force $inside
Write-Host 'the setup.exe and its HIDE.exe are signed'
