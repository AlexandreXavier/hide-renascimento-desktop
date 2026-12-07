#!/bin/bash
# The tests of HIDE para Mac, with the full log in a file and only the verdict on screen.
#
#   scripts/test.sh core          cargo fmt, clippy -D warnings and cargo test; hide-core has nothing from Apple,
#                                 and «Acerca da HIDE» has the notices of what ships (scripts/notices.sh)
#   scripts/test.sh build [ARGS]  the universal app (arm64 + x86_64, Release) and the UI tests compile
#   scripts/test.sh ui    [ARGS]  the UI tests on this Mac (the first run asks for permission to control the app)
#
# ARGS go to xcodebuild, e.g. CODE_SIGNING_ALLOWED=NO, or -only-testing:HIDEUITests/SectionsUITests.
# Set HIDE_DERIVED_DATA to put Xcode's build elsewhere, and CARGO_TARGET_DIR for cargo's.
#
# Signing: the Keychain group of the identity, the app group of the contacts and the associated
# domain of the contact links need the app signed with the development profile «HIDE para Mac
# Development» and an Apple Development identity of the team. Where both are installed the app is
# signed with them; elsewhere, as on CI, it is built unsigned, and the UI tests refuse to run.
# HIDE_SIGN=yes or HIDE_SIGN=no decides instead of looking.
# Exit status is the tests' own.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
derived=${HIDE_DERIVED_DATA:-$root/.build/DerivedData}
target=${1:-}
[ $# -gt 0 ] && shift

log="${TMPDIR:-/tmp}/hide-mac-test-$target.log"

# Runs the command into the log, then prints what failed and the count.
run() {
  local status=0
  "$@" >> "$log" 2>&1 || status=$?
  grep -E "^error|error:|: error|^warning: |panicked|test result:|Test Case .* failed|XCTAssert|Executed [0-9]+ test|\*\* .* (SUCCEEDED|FAILED) \*\*|^Diff in" "$log" \
    | grep -v "^\s*$" | sort -u | tail -40 || true
  [ $status = 0 ] || echo "FAILED ($status): $*"
  return $status
}

# The engine stays portable (ADR-0001): no crate of Apple's frameworks among hide-core's dependencies.
core_is_portable() {
  local apple
  apple=$(cargo tree -p hide-core --locked -e normal,build --prefix none \
    | grep -E "^(objc2|block2|dispatch2|core-foundation|core-graphics|security-framework|cocoa)" || true)
  [ -z "$apple" ] || { echo "hide-core depends on Apple's frameworks: $apple"; return 1; }
}

# The app is universal, for macOS 12.0, with HIDE's bundle ID.
app_is_universal() {
  local app="$derived/Build/Products/Release/HIDE.app"
  local archs version id
  archs=$(xcrun lipo -archs "$app/Contents/MacOS/HIDE")
  version=$(plutil -extract LSMinimumSystemVersion raw "$app/Contents/Info.plist")
  id=$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")
  echo "HIDE.app: $archs, macOS $version, $id"
  [[ " $archs " == *" arm64 "* && " $archs " == *" x86_64 "* ]] || { echo "not universal"; return 1; }
  [ "$version" = "12.0" ] && [ "$id" = "uk.hideapp.hide" ]
}

# The first version of the Mac is 1.0 (ADR-0002); the build number is set by scripts/release.sh.
app_is_version_1_0() {
  local version
  version=$(plutil -extract CFBundleShortVersionString raw "$derived/Build/Products/Release/HIDE.app/Contents/Info.plist")
  echo "version: $version"
  [ "$version" = "1.0" ]
}

# «Abrir com» and the Dock: the app views PNG and JPEG, and never takes them over as their default app.
app_views_png_and_jpeg() {
  local plist="$derived/Build/Products/Release/HIDE.app/Contents/Info.plist"
  local types role rank
  types=$(plutil -extract CFBundleDocumentTypes.0.LSItemContentTypes json -o - "$plist")
  role=$(plutil -extract CFBundleDocumentTypes.0.CFBundleTypeRole raw "$plist")
  rank=$(plutil -extract CFBundleDocumentTypes.0.LSHandlerRank raw "$plist")
  echo "documents: $role ($rank) of $types"
  [ "$types" = '["public.png","public.jpeg"]' ] && [ "$role" = Viewer ] && [ "$rank" = Alternate ]
}

# Portuguese, English and Spanish, and English on a Mac in any other language (the development
# region). Finder and the system name the document type in each (InfoPlist.strings).
app_speaks_its_languages() {
  local contents="$derived/Build/Products/Release/HIDE.app/Contents"
  local languages region type language name
  languages=$(cd "$contents/Resources" && echo *.lproj)
  region=$(plutil -extract CFBundleDevelopmentRegion raw "$contents/Info.plist")
  type=$(plutil -extract CFBundleDocumentTypes.0.CFBundleTypeName raw "$contents/Info.plist")
  echo "languages: $languages; any other gets: $region"
  [ "$languages" = "en.lproj es.lproj pt-PT.lproj" ] && [ "$region" = en ] || return 1
  for language in pt-PT en es; do
    name=$(plutil -extract "$type" raw "$contents/Resources/$language.lproj/InfoPlist.strings" 2>/dev/null) \
      || { echo "«${type}» has no name in $language"; return 1; }
    # The braces matter: in a UTF-8 locale, macOS's bash reads the » as part of a bare name.
    echo "«${type}» in $language: $name"
  done
}

# Whether this Mac has what signing the app takes: an Apple Development identity and the profile.
can_sign() {
  security find-identity -v -p codesigning 2>/dev/null | grep -q '"Apple Development: ' \
    && grep -qs "HIDE para Mac Development" \
      "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles/"* \
      "$HOME/Library/MobileDevice/Provisioning Profiles/"*
}

signing=()
case "${HIDE_SIGN:-auto}" in
  yes) ;;
  no) signing=(CODE_SIGNING_ALLOWED=NO) ;;
  *) can_sign || signing=(CODE_SIGNING_ALLOWED=NO) ;;
esac
for arg in "$@"; do
  [ "$arg" != CODE_SIGNING_ALLOWED=NO ] || signing=(CODE_SIGNING_ALLOWED=NO)
done

# The app signed carries the Keychain group of the identity, the app group of the contacts and the
# domain whose contact links open it.
app_has_its_entitlements() {
  local app="$derived/Build/Products/Release/HIDE.app"
  local entitlements keychain apps domains
  entitlements=$(codesign -d --entitlements - --xml "$app" 2>/dev/null || true)
  keychain=$(plutil -extract keychain-access-groups json -o - - <<< "$entitlements" 2>/dev/null || true)
  # The dots of the key are escaped: plutil reads a dot as a step into the plist.
  apps=$(plutil -extract 'com\.apple\.security\.application-groups' json -o - - <<< "$entitlements" 2>/dev/null || true)
  domains=$(plutil -extract 'com\.apple\.developer\.associated-domains' json -o - - <<< "$entitlements" 2>/dev/null || true)
  echo "keychain groups: ${keychain:-none}; app groups: ${apps:-none}; associated domains: ${domains:-none}"
  [ "$keychain" = '["635BWCCT3R.uk.hideapp.hide"]' ] && [ "$apps" = '["group.uk.hideapp.hide"]' ] \
    && [ "$domains" = '["applinks:app.hideapp.uk"]' ]
}

cd "$root"
: > "$log"
echo "log: $log"
case "$target" in
  core)
    run cargo fmt --all --check
    "$root/scripts/notices.sh" --check
    # The app of HIDE para Windows and HIDE para Linux (ADR-0006) is checked on those systems, in
    # CI; hide-pc's tests that run anywhere run here too.
    run cargo clippy --workspace --exclude hide-tauri --all-targets --locked -- -D warnings
    run cargo test --workspace --exclude hide-tauri --locked
    core_is_portable ;;
  build)
    echo "signing: ${signing[*]:-development profile}"
    run xcodebuild build-for-testing -project "$root/HIDE.xcodeproj" -scheme HIDE -configuration Release \
      -destination "generic/platform=macOS" -derivedDataPath "$derived" ${signing[@]+"${signing[@]}"} "$@"
    app_is_universal
    app_is_version_1_0
    app_views_png_and_jpeg
    app_speaks_its_languages
    [ ${#signing[@]} -gt 0 ] || app_has_its_entitlements ;;
  ui)
    [ ${#signing[@]} = 0 ] || {
      echo "the UI tests need the app signed: no Apple Development identity or «HIDE para Mac Development» profile here"
      exit 1
    }
    run xcodebuild test -project "$root/HIDE.xcodeproj" -scheme HIDE \
      -destination "platform=macOS,arch=$(uname -m)" -derivedDataPath "$derived" "$@" ;;
  *) sed -n 2,16p "$0" | sed 's/^# \{0,1\}//' >&2; exit 2 ;;
esac
echo "OK"
