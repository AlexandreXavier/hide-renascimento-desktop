# Releasing HIDE para Windows and HIDE para Linux

From a tag to the /download of the site. The installers are built and checked by GitHub Actions; the person who releases checks what no runner can, then sends them to the site's private Vercel Blob with a script. HIDE para Windows and HIDE para Linux are numbered apart from the Mac, from 6.0.0 (ADR-0006).

## What is built

| Installer | System | Key in the Vercel Blob | Content type |
| --- | --- | --- | --- |
| `HIDE_<version>_x64-setup.exe` | Windows 10 and 11, x64 | `desktop/windows/HIDE_<version>_x64-setup.exe` | `application/vnd.microsoft.portable-executable` |
| `HIDE_<version>_amd64.deb` | Ubuntu 22.04+, Debian 12+ | `desktop/linux/HIDE_<version>_amd64.deb` | `application/vnd.debian.binary-package` |
| `HIDE-<version>-1.x86_64.rpm` | Fedora 38+ | `desktop/linux/HIDE-<version>-1.x86_64.rpm` | `application/x-rpm` |

The keys follow those of HIDE 4.x in `src/lib/release.ts` of `hide-site` (`desktop/windows/…`, `desktop/linux/…`) and are the names Tauri gives the files, which differ from 4.x's: the site's ticket (#37) points its new artifacts at them. The Blob is private: the /download serves a file only to someone who bought HIDE (ADR-0009).

- **Windows:** an NSIS installer for one user, with no administrator, in `%LOCALAPPDATA%\HIDE\HIDE.exe`. If the WebView2 is missing (a rare Windows 10), the installer downloads Microsoft's bootstrapper and installs it, which needs the internet once; nothing of Microsoft's is bundled. The Start menu and the desktop get the app's name in the installer's language, as `GLOSSARY.md` has it («HIDE for Windows» in English, «HIDE para Windows» in Portuguese and Spanish), so that HIDE 4.x keeps its `HIDE.lnk`. «Abrir com» offers HIDE for PNG and JPEG through a ProgID of its own (`uk.hideapp.hide.imagem`) in `OpenWithProgids`, never as the default app. Apps lists it as «HIDE», next to 4.x's «HIDE». This is `crates/hide-tauri/tauri.windows.conf.json` and the NSIS hooks in `crates/hide-tauri/windows/hooks.nsh`.
- **Linux:** the package `hide`, with the app in `/usr/bin/hide-tauri` and `HIDE.desktop`, which declares `image/png` and `image/jpeg` for «Abrir com» and makes HIDE the default for neither. It depends on WebKitGTK 4.1 and GTK 3, which the package manager brings (not on libsecret: the identity goes to the Secret Service over D-Bus, in Rust), and recommends `gnome-keyring`, a Secret Service for the identity, without requiring it: without one HIDE still hides and reveals open messages (ADR-0008). Tauri's bundler also puts its GStreamer plugin for `asset://` media (`/usr/lib/HIDE/gstreamer-1.0/libgsttauriasset.so`, MIT or Apache-2.0, downloaded with a pinned SHA-256) in both packages, with no setting to leave it out; HIDE does not use it, and its notice belongs with the others in «Acerca da HIDE». HIDE 4.x's package is `hide-whatsapp-desktop`, with `/usr/bin/hide`: the two coexist. Built on Ubuntu 22.04, for the glibc the newer distributions also serve. No AppImage (ADR-0006). This is `crates/hide-tauri/tauri.linux.conf.json`.
- **Both:** identifier `uk.hideapp.hide`, name «HIDE». Updating installs over the version there. The identity (the Credential Manager or the Secret Service) and the contacts (`%APPDATA%\HIDE\contactos.json`, `~/.local/share/hide/contactos.json`) are outside what the installers write, so updating and uninstalling keep them. The webview runs incognito and keeps nothing of what is hidden or revealed on disk: on Linux, WebKitGTK's ephemeral context, in memory, with WebKit's own files (salts, HSTS) in `$XDG_RUNTIME_DIR/uk.hideapp.hide/WebKit` when that folder is in memory, else in `/tmp/uk.hideapp.hide/WebKit`; on Windows, WebView2 InPrivate, whose browser keeps only its own files (its Local State, crash reports, GPU caches) in `%TEMP%\uk.hideapp.hide\WebView2`. Either folder is removed when HIDE quits and when it starts.

## The release workflow

`.github/workflows/release-pc.yml`, on GitHub Actions:

1. **version** checks that `tauri.conf.json`, `crates/hide-tauri/Cargo.toml` and the tag say the same version.
2. **windows** (windows-latest) builds the setup.exe with Tauri's CLI, signs it when it can (below), and runs `crates/hide-tauri/windows/check-installer.ps1`: beside a HIDE 4.x faked as electron-builder installs it, the setup.exe asks for no administrator, installs, offers HIDE in «Abrir com» without changing the app chosen for PNG, starts HIDE with an image, installs again over itself, and uninstalls, leaving the 4.x shortcuts, the identity and the contacts where they were.
3. **linux** (ubuntu-22.04) builds the `.deb` and the `.rpm` and runs `crates/hide-tauri/linux/check-packages.sh`: the packages' names, versions and dependencies; the `.deb` installed, with every library found, a valid `HIDE.desktop` registered for PNG and JPEG but default for neither, HIDE started with an image, reinstalled and removed with the contacts kept; the `.rpm`'s requirements and files; and each installed in a container of Debian 12 and of the latest Fedora.
4. **installers** puts the three in the artifact `hide-pc-<version>`, with their `SHA256SUMS`, also shown in the run's summary.

A tag `pc-v<version>` runs it for a release; the artifact is kept 90 days. A push that changes the packaging, or a run from the Actions tab, runs it as a rehearsal, whose artifact is kept a week. No run publishes anything: no GitHub release, nothing on the site.

## Signing the setup.exe

**HIDE 6.0 ships unsigned** (ADR-0006): no free certificate exists for a paid app sold by an individual in Portugal, and the owner chose not to buy one. Windows shows SmartScreen's «O Windows protegeu o computador» with «Editor desconhecido»; the person clicks «Mais informações» and then «Executar mesmo assim». The support page of the site says so. Everything below is ready for the day a certificate is bought.

The workflow signs only when the repository has the secret **`WINDOWS_SIGNING`**. Without it the setup.exe is built unsigned, with a warning in the run, and the hook is proved instead: a second build signs through it with a certificate made on the runner and trusted only there, and that installer is thrown away.

With the secret, Tauri's `signCommand` runs `crates/hide-tauri/windows/sign.ps1` on `HIDE.exe`, the NSIS plugins, the uninstaller and the setup.exe, and the workflow refuses a setup.exe or a `HIDE.exe` whose signature Windows does not trust. What the owner provides:

1. **A code-signing service or certificate** whose key lives in a cloud HSM, since a key in a file is no longer issued (CA/B Forum, June 2023). Azure Artifact Signing takes individuals only in the US and Canada, so an individual in Portugal looks at an OV or IV certificate with cloud signing (SSL.com eSigner, Certum SimplySign); a company can use Artifact Signing. No certificate avoids SmartScreen's warning on the first downloads: the reputation builds with them. Write here what the first signed setup.exe showed on Windows 11.
2. **The secret `WINDOWS_SIGNING`** in the repository's Actions secrets: a JSON object with `"service"` and that service's credentials, for example `{"service": "<name>", …}`. Never a certificate, a key or a password in the repository.
3. **That service's branch in `sign.ps1`**, which signs one file with SHA-256 and an RFC 3161 timestamp. Until it is written, a secret naming another service fails the build: the setup.exe is never released half-signed.

`scripts/release-pc.sh` refuses a setup.exe without a signature unless given `--unsigned`, which every 6.0 release uses.

## Before every release

What no runner can do. Use the installers of the run of the tag (`gh run download <run> -n hide-pc-<version>`).

1. **The tests pass.** CI is green on the commit of the tag (`check` and `release-pc`). Among them, `scripts/notices-pc.sh --check` says whether the notices of «Acerca da HIDE» (`crates/hide-tauri/notices.txt`) still match the crates and npm packages; when a dependency changed, `scripts/notices-pc.sh` writes them again (it needs cargo-about and `npm ci` in `crates/hide-tauri/ui`).
2. **Images in both directions, open and addressed,** with HIDE web, HIDE para Mac and HIDE para iPhone e iPad: hide a message on the PC and reveal it in each, and hide one in each and reveal it on the PC. At least one image through WhatsApp for Windows, which recompresses it as a JPEG. Compare the 30-digit verification number of a contact on both sides.
3. **The virtual machines: Windows 10, Windows 11 and Ubuntu 22.04,** each clean, then with HIDE 4.x installed:
   - Install, open HIDE, create an identity, save a contact, quit, install the same setup.exe or package again (and, from 6.0.1 on, the previous version and then this one): the identity and the contact are kept. HIDE 4.x still opens, from its own «HIDE» shortcut.
   - On a Windows 10 without WebView2: the installer installs it (with the internet on).
   - **Drag** an image from Explorer or the file manager, from the browser and from WhatsApp for Windows into Ocultar and Extrair, and the result out of the window.
   - **Paste** an image copied from the browser and from a screenshot into Ocultar and Extrair, and copy the result into WhatsApp.
   - **«Abrir com» → HIDE** on a PNG and a JPEG, with HIDE closed and with it open: the image opens in Extrair, in the window there; PNG and JPEG still open in the app they opened in before.
   - **The screen reader:** Narrator and NVDA on Windows, Orca on Ubuntu, reading every control and image, and everything done with the keyboard alone.
   - **The menus, Ajuda and the mode:** Ctrl+1/2/3, Ctrl+O, Ctrl+S and F1 do what their menu items do, once. «Ajuda da HIDE» opens hideapp.uk/support/windows or /support/linux in the browser. With the system switched to dark mode and back (on Ubuntu, in Settings → Appearance), the window follows while it is open.
   - On Ubuntu without a Secret Service (HIDE opened on a bus where nobody offers one, below): open messages still hide and reveal, and «O meu código» says why there is no identity.
   - Uninstall: HIDE and its shortcuts go, 4.x stays.
4. **The steps of the virtual machines,** from ticket #36:

   - **What there is (2026-12-11).** VMware Fusion 13.6.4 on the development iMac, and in `/Volumes/Vouga/HIDE-PC-VMs/` three machines, each with 2 processors, 4 GB, EFI, the network card disconnected and the test user `ensaio`:

     | Machine | System | Disk | Clean snapshot |
     | --- | --- | --- | --- |
     | `Windows10.vmwarevm` («Windows 10 HIDE») | Windows 10 22H2 Pro, English, not activated | 64 GB | `Windows 10 limpo` |
     | `Windows11.vmwarevm` («Windows 11 HIDE») | Windows 11 Pro, Portuguese, not activated, no TPM | 64 GB | `Windows 11 limpo` |
     | `Ubuntu2204.vmwarevm` («Ubuntu 22.04 HIDE») | Ubuntu 22.04.5 Desktop, English with en_GB formats, Portuguese keyboard, GNOME Keyring | 40 GB | `Ubuntu 22.04 limpo` |

     On Windows `ensaio` is an administrator with no password. On Ubuntu its password, needed for `sudo` and to install, is the owner's; the screen never locks itself there (`org.gnome.desktop.screensaver lock-enabled` is false). The ISOs they were made from are in `iso/` with their `SHA256SUMS`. None has VMware Tools: the machines are shut down from inside, never with `vmrun stop`. Each reads a CD from `/Volumes/Vouga/HIDE-PC-VMs/partilha/HIDE.iso`.
   - **Put a version in them.** With the installers of the run of the tag in `FOLDER`:

     ```bash
     P=/Volumes/Vouga/HIDE-PC-VMs/partilha
     rm -rf $P/conteudo && mkdir -p $P/conteudo
     cp FOLDER/HIDE_*_x64-setup.exe FOLDER/HIDE_*_amd64.deb FOLDER/HIDE-*.x86_64.rpm $P/conteudo/
     cp scripts/vm/sem-secret-service.conf $P/conteudo/
     cp crates/hide-macos/tests/fixtures/web/aberta.png $P/conteudo/mensagem-aberta.png
     rm -f $P/HIDE.iso
     hdiutil makehybrid -iso -joliet -default-volume-name HIDEENSAIO -o $P/HIDE.iso $P/conteudo
     ```

     Add HIDE 4.x's installers to `conteudo` for the checks with 4.x installed.
   - **Go back to the clean state and start one.** With the machine off:

     ```bash
     L="/Applications/VMware Fusion.app/Contents/Library"
     V=/Volumes/Vouga/HIDE-PC-VMs/Windows11.vmwarevm/Windows11.vmx
     "$L/vmrun" -T fusion revertToSnapshot "$V" "Windows 11 limpo"
     "$L/vmrun" -T fusion start "$V" gui
     ```

     The snapshots were taken with the CD drive already pointing at `HIDE.iso`.
   - **In the machine.** The disk **HIDEENSAIO** is in Explorer (Windows) or in the dock (Ubuntu). On Windows, open the setup.exe from it: with no signature, SmartScreen says «O Windows protegeu o computador», and «Mais informações» → «Executar mesmo assim» goes on (ADR-0006). On Ubuntu, Linux reads the disk by its ISO 9660 names, in lower case and without the dots of the version (`hide_600_amd64.deb` for 6.0.0), so: `sudo apt update`, then `sudo apt install /media/ensaio/HIDEENSAIO/hide_*_amd64.deb`. A fresh 22.04 lacks WebKitGTK 4.1, and `apt` finds it only after `apt update`: connect the network card in Fusion for these two commands alone, as for the check of WebView2 on Windows 10, which with no network stops at «Failed to install WebView2!».
   - **The Secret Service on Ubuntu.** It is on: GNOME Keyring runs in the session and its login keyring opens with the login, because `ensaio` logs in with a password. If the desktop came up without asking for it, the login keyring is still locked, and GNOME asks for the password of `ensaio` the first time HIDE keeps the identity; until it is typed, «Criar identidade» says the identity could not be read or saved. `busctl --user status org.freedesktop.secrets` shows it: `gnome-keyring-daemon --daemonize --login`. To check HIDE without one, open HIDE on a bus of its own where nobody offers it, from a terminal:

     ```bash
     dbus-run-session --config-file=/media/ensaio/HIDEENSAIO/sem-secret-service.conf -- hide-tauri
     ```

     Closing that window turns it back on; nothing in the machine changes.
   - **To make them again:**
     1. Download the ISOs: Windows 10 and Windows 11 from Microsoft's download pages (the links last 24 hours), Ubuntu 22.04 Desktop from releases.ubuntu.com, and check them with the SHA-256 the pages give.
     2. **Windows.** `scripts/vm/windows-vm.sh Windows10 windows9-64 <ISO> en-GB` and `scripts/vm/windows-vm.sh Windows11 windows11-64 <ISO> pt-PT`. Start the machine and, in Fusion's window, press a key when it says «Press any key to boot from CD or DVD» (in the EFI boot manager that shows up if you miss it, choose the first CDROM). The rest installs alone from `scripts/vm/autounattend.xml` and ends on the desktop of `ensaio`: about 40 minutes for Windows 10 and over an hour for Windows 11 on Vouga. The machines take 10 GB (Windows 10, Ubuntu) and 18 GB (Windows 11) of Vouga.
     3. **Ubuntu.** `vmware-vdiskmanager -c -s 40GB -a lsilogic -t 0`, and a `.vmx` like the Windows one with `guestOS = "ubuntu-64"`, one CD with the ISO and no second. In the installer: English, the Portuguese keyboard, «Normal installation» with no updates or third-party software, «Erase disk», Lisbon, the user `ensaio` and «Require my password to log in» (with automatic login the login keyring stays locked). Then, in a terminal: `gsettings set org.gnome.desktop.screensaver lock-enabled false`, and, if the time zone or the formats came out wrong, `timedatectl set-timezone Europe/Lisbon` and `localectl set-locale LANG=en_GB.UTF-8` (the ISO has no Portuguese locale).
     4. Shut each down from inside, point its last CD at `partilha/HIDE.iso` in the `.vmx` (`sata0:2.fileName` on Windows, `sata0:1.fileName` with `sata0:1.startConnected = "TRUE"` on Ubuntu), disconnect the Windows ISO (`sata0:1.startConnected = "FALSE"`), and take the clean snapshot with `vmrun -T fusion snapshot <vmx> "<name>"`.

## Steps

1. **The version.** Set it in `crates/hide-tauri/tauri.conf.json` and `crates/hide-tauri/Cargo.toml`, on `main`.
2. **The tag.** `git tag pc-v<version>` on that commit and `git push origin pc-v<version>`. Wait for `release-pc` to be green.
3. **The checks above**, with the artifact of that run.
4. **Upload.** `scripts/release-pc.sh --dry-run FOLDER` checks the three against `SHA256SUMS` and the signature, and prints each key with its size and SHA-256. Then, with the token of the Blob store of the site in `BLOB_READ_WRITE_TOKEN` (from the site's Vercel settings; never in a file of this repository) and the Vercel CLI, `scripts/release-pc.sh FOLDER` uploads them. It never replaces a key already in the store: a version on the site keeps its SHA-256. `--unsigned` accepts the unsigned setup.exe of HIDE 6.0 and marks it NOT SIGNED in the listing.
5. **The site.** In `src/lib/release.ts` of `hide-site`, the new artifacts with the keys, sizes, date and SHA-256 the script printed, and HIDE 4.x as «versão anterior». Publishing the site needs the owner's OK.
