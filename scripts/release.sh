#!/bin/bash
# Archives, signs and uploads the next build of HIDE para Mac to App Store Connect.
#
#   scripts/release.sh            upload origin/main as the next build of the Mac
#   scripts/release.sh --dry-run  only print the build number it would use
#
# The build number is the highest one App Store Connect already has for the Mac, plus one; the
# project keeps CURRENT_PROJECT_VERSION = 1 and the number is set at archive time. The Mac's builds
# are counted apart from the iPhone's, which share the app record (ADR-0002). The version (1.0) is
# the project's MARKETING_VERSION. After the upload: docs/release.md, from "Processing".
#
# Needs ~/.appstoreconnect/ (never in the repo), the same folder as HIDE para iPhone e iPad:
#   env                       ASC_KEY_ID, ASC_ISSUER_ID and ASC_APP_ID, shared with the iPhone's script, and
#                             what is only the Mac's, each with its default:
#                               MAC_APP_CERTIFICATE        Apple Distribution
#                               MAC_INSTALLER_CERTIFICATE  3rd Party Mac Developer Installer
#                               MAC_APP_PROFILE            HIDE para Mac App Store
#   private_keys/AuthKey_<ASC_KEY_ID>.p8
#   tools/asc
#   signing/                  the keychain with the certificates above (hide-signing.keychain-db,
#                             password in keychain.pass); the profile is installed on this Mac
# The archive is signed as the project says (the development profile); the export signs it again
# for the Mac App Store, with the three above, and uploads it.
#
# Where things are, for tests (never needed otherwise): ASC_HOME is the folder above, ASC_TOOL the
# asc, XCODEBUILD the xcodebuild, SECURITY the security, and RELEASE_DIR where the archive goes.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)

dry_run=no
case "${1:-}" in
  "") ;;
  --dry-run) dry_run=yes ;;
  *) echo "usage: scripts/release.sh [--dry-run]" >&2; exit 2 ;;
esac
[ $# -le 1 ] || { echo "usage: scripts/release.sh [--dry-run]" >&2; exit 2; }

asc_home=${ASC_HOME:-$HOME/.appstoreconnect}
# shellcheck source=/dev/null
source "$asc_home/env"
: "${ASC_KEY_ID:?ASC_KEY_ID is not in $asc_home/env}"
: "${ASC_ISSUER_ID:?ASC_ISSUER_ID is not in $asc_home/env}"
: "${ASC_APP_ID:?ASC_APP_ID is not in $asc_home/env}"
: "${MAC_APP_CERTIFICATE:=Apple Distribution}"
: "${MAC_INSTALLER_CERTIFICATE:=3rd Party Mac Developer Installer}"
: "${MAC_APP_PROFILE:=HIDE para Mac App Store}"
asc=${ASC_TOOL:-$asc_home/tools/asc}
xcodebuild=${XCODEBUILD:-xcodebuild}
security=${SECURITY:-security}
work=${RELEASE_DIR:-$root/.build/release}
team=635BWCCT3R

# The highest build number uploaded for the Mac, compared as numbers.
last=$("$asc" GET "/v1/builds?filter[app]=$ASC_APP_ID&filter[preReleaseVersion.platform]=MAC_OS&sort=-uploadedDate&limit=200&fields[builds]=version" |
  python3 -c 'import json,sys; print(max([int(b["attributes"]["version"]) for b in json.load(sys.stdin)["data"]] or [0]))') ||
  { echo "App Store Connect did not give the builds of the Mac" >&2; exit 1; }
next=$((last + 1))
version=$(awk -F' = ' '/MARKETING_VERSION/ { gsub(/[ ;\t]/, "", $2); print $2; exit }' "$root/HIDE.xcodeproj/project.pbxproj")
echo "HIDE for Mac $version ($next); App Store Connect has up to $last for the Mac"
[ "$dry_run" = yes ] && exit 0

# Only what is on main goes to the store.
git -C "$root" fetch -q origin
if [ -n "$(git -C "$root" status --porcelain --untracked-files=no)" ] ||
   [ "$(git -C "$root" rev-parse HEAD)" != "$(git -C "$root" rev-parse origin/main)" ]; then
  echo "check out origin/main with a clean tree first" >&2; exit 1
fi

key=(-authenticationKeyPath "$asc_home/private_keys/AuthKey_$ASC_KEY_ID.p8"
     -authenticationKeyID "$ASC_KEY_ID" -authenticationKeyIssuerID "$ASC_ISSUER_ID")
rm -rf "$work"; mkdir -p "$work"
archive="$work/HIDE.xcarchive"

# One archive for both architectures: the destination is any Mac, not this one.
echo "archive: $work/archive.log"
"$xcodebuild" archive -project "$root/HIDE.xcodeproj" -scheme HIDE -configuration Release \
  -destination 'generic/platform=macOS' -archivePath "$archive" -derivedDataPath "$work/DerivedData" \
  CURRENT_PROJECT_VERSION="$next" > "$work/archive.log" 2>&1 ||
  { grep -E "error:" "$work/archive.log" | sort -u | head -20; exit 1; }

# What the store gets: the number just set, both architectures, macOS 12.
app="$archive/Products/Applications/HIDE.app/Contents"
got=$(plutil -extract CFBundleVersion raw "$app/Info.plist")
archs=$(xcrun lipo -archs "$app/MacOS/HIDE")
minimum=$(plutil -extract LSMinimumSystemVersion raw "$app/Info.plist")
echo "  HIDE.app: build $got, $archs, macOS $minimum"
[ "$got" = "$next" ] || { echo "expected $next" >&2; exit 1; }
[[ " $archs " == *" arm64 "* && " $archs " == *" x86_64 "* ]] || { echo "the archive is not universal: $archs" >&2; exit 1; }
[ "$minimum" = "12.0" ] || { echo "expected macOS 12.0 as the minimum, not $minimum" >&2; exit 1; }

cat > "$work/export-options.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>method</key><string>app-store-connect</string>
	<key>destination</key><string>upload</string>
	<key>teamID</key><string>$team</string>
	<key>signingStyle</key><string>manual</string>
	<key>signingCertificate</key><string>$MAC_APP_CERTIFICATE</string>
	<key>installerSigningCertificate</key><string>$MAC_INSTALLER_CERTIFICATE</string>
	<key>provisioningProfiles</key>
	<dict>
		<key>uk.hideapp.hide</key><string>$MAC_APP_PROFILE</string>
	</dict>
	<key>uploadSymbols</key><true/>
	<key>manageAppVersionAndBuildNumber</key><false/>
</dict>
</plist>
EOF

"$security" unlock-keychain -p "$(cat "$asc_home/signing/keychain.pass")" "$asc_home/signing/hide-signing.keychain-db"
echo "export and upload: $work/export.log"
"$xcodebuild" -exportArchive -archivePath "$archive" -exportOptionsPlist "$work/export-options.plist" \
  -exportPath "$work/export" "${key[@]}" > "$work/export.log" 2>&1 ||
  { grep -iE "error" "$work/export.log" | sort -u | head -20; exit 1; }
grep -iE "warning|upload|EXPORT SUCCEEDED" "$work/export.log" | sort -u | tail -5
echo "uploaded HIDE for Mac $version ($next): next steps in docs/release.md"
