# Releasing a build

From `main` to App Review, for HIDE for Mac. It is adapted from the notes of HIDE for iPhone and iPad, whose record in App Store Connect it shares (ADR-0002). The texts and answers of the store page are in [app-store-listing.md](app-store-listing.md).

## Tools

- **`scripts/release.sh`** archives `origin/main` for `generic/platform=macOS` (one universal build, arm64 and x86_64), signs it for the Mac App Store and uploads it. The build number is set at archive time to the highest one the record has **for the Mac** in App Store Connect, plus one, so the project keeps `CURRENT_PROJECT_VERSION = 1`. The Mac's numbers are counted apart from the iPhone's. The version is the project's `MARKETING_VERSION`, 1.0 to begin with, and advances apart from the iPhone's. `--dry-run` only prints the number. The script refuses a tree that differs from `origin/main`, and an archive that is not the number it asked for, not universal or not for macOS 12.
- **`~/.appstoreconnect/`** is the iPhone's folder, never in the repo. The script reads these names from its `env` file:

  | Name | Meaning | Default |
  | --- | --- | --- |
  | `ASC_KEY_ID`, `ASC_ISSUER_ID` | the App Store Connect API key (`private_keys/AuthKey_<ASC_KEY_ID>.p8`) | none: required |
  | `ASC_APP_ID` | the app of the record, shared with the iPhone | none: required |
  | `MAC_APP_CERTIFICATE` | the Apple Distribution certificate that signs the app | `Apple Distribution` |
  | `MAC_INSTALLER_CERTIFICATE` | the Mac installer certificate that signs the package the Mac App Store takes | `3rd Party Mac Developer Installer` |
  | `MAC_APP_PROFILE` | the provisioning profile of the Mac App Store | `HIDE para Mac App Store` |

  `APP_PROFILE` and `SHARE_PROFILE`, in the same file, are the iPhone's and are not read. The certificates are in `signing/hide-signing.keychain-db` (password in `keychain.pass`), which the script unlocks, and the profile is installed on the Mac that releases. The archive itself is signed as the project says, with the development profile «HIDE para Mac Development», which that Mac must have too; the export signs it again.
- **Where the script looks, for tests only.** `ASC_HOME` is the folder above, `ASC_TOOL` the `asc` in it, `XCODEBUILD` and `SECURITY` the tools it runs and `RELEASE_DIR` where the archive and its logs go (`.build/release` by default). `crates/hide-app/tests/release.rs` points them at fakes, so it needs no credentials and also runs on CI.
- **`~/.appstoreconnect/tools/asc METHOD PATH [JSON]`** makes one App Store Connect API call.
- **Safari driven by AppleScript** handles what the API does not, such as the encryption answers and the privacy label: `osascript -e 'tell application "Safari" to do JavaScript "…" in front document'`. "Allow JavaScript from Apple Events" is on in Safari › Developer. The preview browser times out on App Store Connect pages, so use Safari.
- **`scripts/screenshots/make.sh OUT [LANGUAGE...]`** makes the screenshots of the page (2880 × 1800, in English and Spanish) with a UI test, and nothing else. See the script's header. In App Store Connect they go in the screenshot set `APP_DESKTOP` of each language of the Mac version.
- **The Rust toolchain of `rust-toolchain.toml`** must be installed (`rustup toolchain install`): the archive builds the Rust library for both architectures.

## Once, before the first upload

Done by a person, not by the script. The first build of the Mac cannot be archived for the store without them:

1. In App Store Connect, add the macOS platform to the record and create version 1.0 for it. The page is filled from [app-store-listing.md](app-store-listing.md).
2. In the developer account, create the Mac installer certificate (**Mac Installer Distribution**; the account of HIDE issued it as **3rd Party Mac Developer Installer**, the name the script expects by default) and the profile **HIDE para Mac App Store** (Mac App Store distribution, `uk.hideapp.hide`, with the app group `group.uk.hideapp.hide`, the Keychain group and the associated domain of the entitlements). Put the certificate in the signing keychain and the profile in `~/Library/Developer/Xcode/UserData/Provisioning Profiles/`.

## Before every release

What no runner can do: GitHub has no macOS 12 machine, and the other HIDE are not on CI. Check all three before `scripts/release.sh`.

0. **The tests pass.** `scripts/test.sh core`, `scripts/test.sh build` and, on a Mac that can sign, `scripts/test.sh ui`.
1. **Images in both directions, open and addressed.** With the build to release, hide a message in a photo on the Mac and reveal it in HIDE for iPhone and iPad and in HIDE web; hide one in each of those and reveal it on the Mac. That is both directions with each of the two, with an open message and with an addressed message (the contact's code from the other HIDE, the Mac's from «O meu código»). Send at least one of the images through WhatsApp for Mac, which recompresses it as a JPEG, and drag one into the window. Compare the 30-digit verification number of a contact on both.
2. **The macOS 12 virtual machine: identity and contacts are kept.** Open the app in the virtual machine, create an identity, save a contact, quit and open it again: both must be there. The contacts are in the file `~/Library/Group Containers/group.uk.hideapp.hide/contactos.json`, which macOS 12 accepted in the last check (ADR-0002). If a release stops finding the group there, the contacts are in the container of the app itself, `~/Library/Containers/uk.hideapp.hide/`: that is the fallback, and only the continuity with the iPad version is lost. Try as well what the last check did not: hiding and saving an image, an addressed message, the QR read in an image, contact links, «Acerca da HIDE», Ajuda and the other languages.
3. **The steps of the virtual machine,** from ticket #4:

   - **What there is (2026-12-01).** VMware Fusion 13.6.3 on the development iMac, which runs it though no recent Fusion lists it. The machine is `/Volumes/Vouga/HIDE-macOS12/macOS12.vmwarevm` («macOS 12 HIDE»): macOS 12.7.6, 2 processors, 8 GB, a 60 GB disk, no network, the test user `ensaio`, no Apple account. Its snapshot `macOS 12 limpo` is macOS and the user, without HIDE. The machine reads its CD from `/Volumes/Vouga/HIDE-macOS12/partilha/HIDE.iso`. It is registered in the account as «macOS 12 HIDE (VM)», UUID `564D50E0-3B26-23DA-B296-BA079E3BEFAF`, in the profile «HIDE para Mac Development» with the iMac, so a build signed with it opens there.
   - **Put a version in it.** On the iMac, from the root of the repository:

     ```bash
     B=/Volumes/Vouga/HIDE-macOS12/build; P=/Volumes/Vouga/HIDE-macOS12/partilha
     HIDE_DERIVED_DATA=$B/dd CARGO_TARGET_DIR=$B/target HIDE_SIGN=yes scripts/test.sh build
     mkdir -p $P/conteudo
     ditto -c -k --keepParent --norsrc --noextattr $B/dd/Build/Products/Release/HIDE.app $P/conteudo/HIDE.zip
     cp crates/hide-macos/tests/fixtures/web/aberta.png $P/conteudo/mensagem-aberta.png
     rm -f $P/HIDE.iso
     hdiutil makehybrid -iso -joliet -default-volume-name HIDEENSAIO -o $P/HIDE.iso $P/conteudo
     ```

     The `.app` must go inside a `.zip`: copied directly into the image, its signature stops being valid.
   - **Go back to the clean state and start it.** With the machine off:

     ```bash
     V=/Volumes/Vouga/HIDE-macOS12/macOS12.vmwarevm/macOS12.vmx
     L="/Applications/VMware Fusion.app/Contents/Library"
     "$L/vmrun" -T fusion revertToSnapshot "$V" "macOS 12 limpo"
     "$L/vmrun" -T fusion start "$V" gui
     ```

     The snapshot was taken with the CD drive already pointing at `HIDE.iso`. If the machine is on, shut it down from its own Apple menu before reverting.
   - **In the machine.** Log in as `ensaio`, open the disk **HIDEENSAIO**, copy `HIDE.zip` to the desktop, open it and open **HIDE**. Each start takes several minutes.
   - **What the last check found (macOS 12.7.6, Intel).** HIDE opens in English, the machine's language; Create identity works, with the code and the QR; a contact saved by code shows its verification number; after quitting and opening again, the identity and the contact are kept; the contacts file is in the group container; dropping `mensagem-aberta.png` on the app's icon opens Reveal with the right message, with accents and emoji. macOS 13 and 14 have not been seen.
   - **To make the machine again:**
     1. Download the `InstallAssistant.pkg` of macOS 12.7.6 (12.4 GB) from Apple's catalogue, and check its signature with `pkgutil --check-signature`.
     2. Build the installer app: extract the package's `Payload`, and put the package itself in `Install macOS Monterey.app/Contents/SharedSupport/SharedSupport.dmg`.
     3. Create the machine with `vmcli VM Create -c darwin21-64` and `vmware-vdiskmanager -c -s 60GB -a lsilogic -t 0`. In the `.vmx`: `firmware = "efi"`, `smc.present = "TRUE"`, `board-id.reflectHost = "FALSE"`, `ethernet0.startConnected = "FALSE"`.
     4. The installer disk: Fusion's «Create macOS Installer.tool» fails on the iMac (Apple's `unzip` no longer writes through shortcuts). Use an empty virtual disk (`hdiutil create -size 16g -fs HFS+J -layout GPTSPUD`) and, with an administrator's password, `createinstallmedia --volume <volume> --nointeraction`; attach the `.dmg` to the machine with a flat `.vmdk` descriptor.
     5. In the installer, erase the virtual disk as APFS (GUID), install, choose «no internet» and create the user `ensaio`.

     The installation took about 1 h 40 on the external disk. The machine takes 48 GB of Vouga, which also holds the Time Machine copies; once not needed, `Installer.dmg` inside the machine (16 GB), the `Applications` folder with the installer (12 GB) and the `build` folder (1.4 GB) can be deleted.

## Steps

1. **Upload.** `scripts/release.sh`. It refuses a tree that differs from `origin/main`.
2. **Processing.** Wait until the build is `VALID`:
   `asc GET "/v1/builds?filter[app]=$ASC_APP_ID&filter[preReleaseVersion.platform]=MAC_OS&filter[version]=N&fields[builds]=processingState"`.
3. **Encryption.** App Store Connect asks about encryption on every build, because the project does not declare `ITSAppUsesNonExemptEncryption` (see the Encryption row of the listing). The answers are "Standard encryption algorithms instead of, or in addition to, using or accessing the encryption within Apple's OS", then "No" to distribution in France.
4. **TestFlight.** The internal group "Equipa HIDE" gets every build of the record and notifies its testers by itself, so a `buildBetaNotifications` call answers 409. On the first Mac build, look that the testers do see the Mac build in TestFlight.
5. **Attach the build to the version** of the Mac:
   `asc PATCH /v1/appStoreVersions/VERSION_ID/relationships/build '{"data":{"type":"builds","id":"BUILD_ID"}}'`.
   `asc GET "/v1/apps/$ASC_APP_ID/appStoreVersions?filter[platform]=MAC_OS&filter[appStoreState]=PREPARE_FOR_SUBMISSION"` gives VERSION_ID.
6. **Submit.** Create a `reviewSubmissions` for the app with `platform` `MAC_OS`, add the version as a `reviewSubmissionItems`, then PATCH the submission with `submitted: true`. The Mac and the iPhone are submitted apart.

## After a rejection

- **Information Needed (Guideline 2.1).** Answer in the App Review notes (`appStoreReviewDetails.notes`). A screen recording of the Mac goes in as an `appStoreReviewAttachments`:
  1. POST with `fileName`, `fileSize` and the review detail.
  2. PUT each `uploadOperations` part.
  3. PATCH `uploaded: true` with the file's MD5 as `sourceFileChecksum`.
- **Resubmit the same build.** First PATCH the rejected `reviewSubmissionItems` to `resolved: true`, then PATCH the submission to `submitted: true`. Without the first step the API answers 409 "Version is not ready".
