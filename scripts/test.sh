#!/bin/bash
# The tests of HIDE para Mac, with the full log in a file and only the verdict on screen.
#
#   scripts/test.sh core          cargo fmt, clippy -D warnings and cargo test; hide-core has nothing from Apple
#   scripts/test.sh build [ARGS]  the universal app (arm64 + x86_64, Release) and the UI tests compile
#   scripts/test.sh ui    [ARGS]  the UI tests on this Mac (the first run asks for permission to control the app)
#
# ARGS go to xcodebuild, e.g. CODE_SIGNING_ALLOWED=NO, or -only-testing:HIDEUITests/SectionsUITests.
# Set HIDE_DERIVED_DATA to put Xcode's build elsewhere, and CARGO_TARGET_DIR for cargo's.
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

cd "$root"
: > "$log"
echo "log: $log"
case "$target" in
  core)
    run cargo fmt --all --check
    run cargo clippy --workspace --all-targets --locked -- -D warnings
    run cargo test --workspace --locked
    core_is_portable ;;
  build)
    run xcodebuild build-for-testing -project "$root/HIDE.xcodeproj" -scheme HIDE -configuration Release \
      -destination "generic/platform=macOS" -derivedDataPath "$derived" "$@"
    app_is_universal
    app_views_png_and_jpeg ;;
  ui)
    run xcodebuild test -project "$root/HIDE.xcodeproj" -scheme HIDE \
      -destination "platform=macOS,arch=$(uname -m)" -derivedDataPath "$derived" "$@" ;;
  *) sed -n 2,10p "$0" | sed 's/^# \{0,1\}//' >&2; exit 2 ;;
esac
echo "OK"
