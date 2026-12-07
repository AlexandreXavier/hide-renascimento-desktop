# The setup.exe of HIDE para Windows, installed, updated and uninstalled on this Windows, beside a
# HIDE 4.x faked as electron-builder installs it: its shortcuts, its uninstall entry and a choice
# of app for PNG. The release workflow runs it on windows-latest (ticket #34).
#
#   pwsh -NoProfile -File crates/hide-tauri/windows/check-installer.ps1 SETUP.EXE IMAGE.PNG VERSION
#
# Fails at the first thing that is not as it should be.
#
# It installs and uninstalls HIDE, replaces a HIDE 4.x's HIDE.exe and the app chosen for PNG, and
# writes an identity and contacts of its own where a person's are (the Credential Manager's
# uk.hideapp.hide.identidade/v1, and %APPDATA%\HIDE\contactos.json): it runs only on a CI runner,
# which GitHub Actions marks with GITHUB_ACTIONS=true.
param(
  [Parameter(Mandatory)][string] $Setup,
  [Parameter(Mandatory)][string] $Image,
  [Parameter(Mandatory)][string] $Version
)
$ErrorActionPreference = 'Stop'

if ($env:GITHUB_ACTIONS -ne 'true') {
  [Console]::Error.WriteLine("$(Split-Path -Leaf $PSCommandPath) runs only on a CI runner (GITHUB_ACTIONS=true): it installs HIDE and replaces the identity and contacts of whoever runs it")
  exit 1
}

function Check([bool] $ok, [string] $what) {
  if (-not $ok) { throw "FAILED: $what" }
  Write-Host "ok: $what"
}

$shell = New-Object -ComObject WScript.Shell
function Target([string] $shortcut) { $shell.CreateShortcut($shortcut).TargetPath }
function Same([string] $a, [string] $b) { [string]::Equals($a, $b, 'OrdinalIgnoreCase') }

$programs = [Environment]::GetFolderPath('Programs')
$desktop = [Environment]::GetFolderPath('Desktop')
$folder = Join-Path $env:LOCALAPPDATA 'HIDE'
$exe = Join-Path $folder 'HIDE.exe'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\HIDE'
$classes = 'HKCU:\Software\Classes'
$progId = 'uk.hideapp.hide.imagem'
$extensions = '.png', '.jpg', '.jpeg'
$contacts = Join-Path $env:APPDATA 'HIDE\contactos.json'

# The app an extension opens with for this person (the default value of its key), if any.
function DefaultOf([string] $extension) {
  $key = Get-Item "$classes\$extension" -ErrorAction SilentlyContinue
  if ($key) { $key.GetValue('') } else { $null }
}

# The ProgIDs «Abrir com» offers for an extension.
function OpenWith([string] $extension) {
  $key = Get-Item "$classes\$extension\OpenWithProgids" -ErrorAction SilentlyContinue
  if ($key) { $key.GetValueNames() } else { @() }
}
$identity = 'uk.hideapp.hide.identidade/v1'

# The app the person chose for an extension in «Abrir com → Escolher outra aplicação», where Windows
# keeps it, under Explorer's FileExts: its ProgId, or none.
$fileExts = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts'
function UserChoiceOf([string] $extension) {
  $key = Get-Item "$fileExts\$extension\UserChoice" -ErrorAction SilentlyContinue
  if ($key) { $key.GetValue('ProgId') } else { $null }
}
$choices = @{}
foreach ($extension in $extensions) { $choices[$extension] = UserChoiceOf $extension }

# HIDE 4.x, as electron-builder installs it for one user, and the person's own choice for PNG.
$old = Join-Path $env:LOCALAPPDATA 'Programs\HIDE\HIDE.exe'
New-Item -ItemType Directory -Force (Split-Path $old) | Out-Null
Copy-Item "$env:WINDIR\System32\notepad.exe" $old
foreach ($place in $programs, $desktop) {
  $link = $shell.CreateShortcut((Join-Path $place 'HIDE.lnk'))
  $link.TargetPath = $old
  $link.Save()
}
$oldKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\0b9e6a4e-hide-4x'
New-Item -Force $oldKey | Out-Null
Set-ItemProperty $oldKey DisplayName 'HIDE 4.1.1'
New-Item -Force "$classes\.png" | Out-Null
Set-Item "$classes\.png" 'hide4.test.png'
$jpgDefault = (DefaultOf ".jpg")

# An identity and contacts of HIDE 6.0, as if a version were already in use.
New-Item -ItemType Directory -Force (Split-Path $contacts) | Out-Null
[IO.File]::WriteAllText($contacts, '{"contactos":[{"nome":"Ana"}]}')
cmdkey "/generic:$identity" /user:v1 /pass:chave-de-teste | Out-Null

function Install([string] $what) {
  $process = Start-Process $Setup -ArgumentList '/S' -Wait -PassThru
  Check ($process.ExitCode -eq 0) "$what exits 0"
}

function Kept([string] $after) {
  Check ((Get-Content -Raw $contacts) -eq '{"contactos":[{"nome":"Ana"}]}') "the contacts are kept $after"
  Check ((cmdkey "/list:$identity" | Out-String) -match [regex]::Escape($identity)) "the identity is kept $after"
  foreach ($place in $programs, $desktop) {
    Check (Same (Target (Join-Path $place 'HIDE.lnk')) $old) "HIDE 4.x's HIDE.lnk in $place is its own $after"
  }
  Check (Test-Path $old) "HIDE 4.x is still installed $after"
  Check (Test-Path $oldKey) "HIDE 4.x is still in Apps $after"
  Check ((Get-Item "$classes\.png").GetValue('') -eq 'hide4.test.png') "the app chosen for PNG is the person's $after"
  Check ((DefaultOf ".jpg") -eq $jpgDefault) "the app for JPEG is unchanged $after"
  foreach ($extension in $extensions) {
    $choice = UserChoiceOf $extension
    Check (($choice -eq $choices[$extension]) -and ($choice -ne $progId)) "the person's choice of app for $extension is unchanged ($choice) $after"
  }
}

# Per user: the setup.exe asks for no administrator.
$manifest = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($Setup))
Check ($manifest -match 'requestedExecutionLevel\s+level="asInvoker"') 'the setup.exe runs as the person, without administrator'

Install 'the installation'
Check (Test-Path $exe) "HIDE.exe is in $folder"
Check (Test-Path (Join-Path $folder 'uninstall.exe')) 'the uninstaller is beside it'
$info = (Get-Item $exe).VersionInfo
Check ($info.FileDescription -eq 'HIDE') "HIDE.exe is described as HIDE ($($info.FileDescription))"
Check ($info.ProductVersion -like "$Version*") "HIDE.exe is version $Version ($($info.ProductVersion))"
$entry = Get-ItemProperty $uninstallKey
Check ($entry.DisplayName -eq 'HIDE' -and $entry.DisplayVersion -eq $Version) "Apps lists HIDE $Version"

# The shortcuts are named as GLOSSARY.md names the app in the installer's language, which is
# Windows's own when the installer has it, else English, its first.
$language = [Globalization.CultureInfo]::CurrentUICulture.TwoLetterISOLanguageName
$name = if ($language -in 'pt', 'es') { 'HIDE para Windows' } else { 'HIDE for Windows' }
$names = 'HIDE for Windows', 'HIDE para Windows'
foreach ($place in $programs, $desktop) {
  $shortcut = Join-Path $place "$name.lnk"
  Check ((Test-Path $shortcut) -and (Same (Target $shortcut) $exe)) "«$name» in $place opens HIDE.exe (Windows in $language)"
}
Check (@(Get-ChildItem $programs -Recurse -Filter *.lnk | Where-Object { Same (Target $_.FullName) $exe }).Count -eq 1) 'the Start menu has one shortcut to HIDE 6'

$command = (Get-Item "$classes\$progId\shell\open\command").GetValue('')
Check ($command -eq "`"$exe`" `"%1`"") "the ProgID opens the image with HIDE.exe ($command)"
foreach ($extension in $extensions) {
  $listed = (OpenWith $extension)
  Check ($listed -contains $progId) "«Abrir com» offers HIDE for $extension"
}
Kept 'after installing'

# Every file under a folder, if it is there.
function FilesIn([string] $where) {
  if (Test-Path $where) { @(Get-ChildItem $where -Recurse -File -Force -ErrorAction SilentlyContinue) } else { @() }
}

# «Nada de dados no disco»: WebView2 keeps its browser's files in the app's folder in the temporary
# folder, none of which holds the message the image revealed nor the image, and the app removes it
# when it quits; Tauri's own folder for the webview's data is never used.
$webview = Join-Path ([IO.Path]::GetTempPath()) 'uk.hideapp.hide\WebView2'
$tauriDefault = Join-Path $env:LOCALAPPDATA 'uk.hideapp.hide\EBWebView'
$latin1 = [Text.Encoding]::Latin1
$imageBytes = [IO.File]::ReadAllBytes((Resolve-Path $Image))
$needles = @(
  $latin1.GetString([Text.Encoding]::UTF8.GetBytes('Mensagem aberta')),
  $latin1.GetString([Text.Encoding]::Unicode.GetBytes('Mensagem aberta')),
  $latin1.GetString($imageBytes, 2000, 64)
)

# «Abrir com» runs the ProgID's command: the app starts with the image and stays open.
$app = Start-Process $exe -ArgumentList "`"$Image`"" -PassThru
Start-Sleep -Seconds 8
Check (-not $app.HasExited) 'HIDE.exe starts with an image and stays open'

$kept = FilesIn $webview
Write-Host "WebView2 keeps $($kept.Count) files in ${webview}"
Check ($kept.Count -gt 0) "WebView2 keeps its browser's files in $webview"
$holding = @()
foreach ($file in $kept) {
  try { $text = $latin1.GetString([IO.File]::ReadAllBytes($file.FullName)) } catch { Write-Host "in use, not read: $($file.FullName)"; continue }
  if (@($needles | Where-Object { $text.Contains($_, [StringComparison]::Ordinal) }).Count -gt 0) { $holding += $file.FullName }
}
Check ($holding.Count -eq 0) "no file of WebView2 holds the message revealed or the image ($($holding -join ', '))"
Check ((FilesIn $tauriDefault).Count -eq 0) "nothing is in Tauri's own folder, $tauriDefault"

# Closed as a person closes it, the app removes WebView2's folder.
Check ($app.CloseMainWindow()) 'the window of HIDE.exe is asked to close'
Check ($app.WaitForExit(30000)) 'HIDE.exe quits when its window is closed'
for ($i = 0; $i -lt 10 -and (Test-Path $webview); $i++) { Start-Sleep -Seconds 1 }
Check (-not (Test-Path $webview)) "HIDE.exe removes $webview when it quits"
Start-Sleep -Seconds 2

Install 'an installation over the one there'
Check (Test-Path $exe) 'HIDE.exe is still there after updating'
Check (@(Get-ChildItem $programs -Recurse -Filter *.lnk | Where-Object { Same (Target $_.FullName) $exe }).Count -eq 1) 'still one shortcut after updating'
Kept 'after updating'

# The uninstaller copies itself elsewhere and returns at once: wait until the app is gone.
Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait
for ($i = 0; $i -lt 60 -and (Test-Path $exe); $i++) { Start-Sleep -Seconds 1 }
for ($i = 0; $i -lt 30 -and (Test-Path $uninstallKey); $i++) { Start-Sleep -Seconds 1 }
Check (-not (Test-Path $exe)) 'uninstalling removes HIDE.exe'
Check (-not (Test-Path $uninstallKey)) 'uninstalling removes HIDE from Apps'
foreach ($place in $programs, $desktop) {
  foreach ($each in $names) {
    Check (-not (Test-Path (Join-Path $place "$each.lnk"))) "uninstalling leaves no «$each» in $place"
  }
}
Check (-not (Test-Path "$classes\$progId")) 'uninstalling removes the ProgID'
foreach ($extension in $extensions) {
  $listed = (OpenWith $extension)
  Check (-not ($listed -contains $progId)) "uninstalling takes HIDE out of «Abrir com» for $extension"
}
Kept 'after uninstalling'
Write-Host 'the installer of HIDE para Windows is as it should be'
