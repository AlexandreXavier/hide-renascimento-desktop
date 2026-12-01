#!/bin/bash
# The Mac App Store screenshots of HIDE para Mac: Hide, Reveal and Contacts, 2880 × 1800, in English
# and Spanish, made by a UI test.
#
#   scripts/screenshots/make.sh OUT [LANGUAGE...]     LANGUAGE is en or es (both by default)
#
# For each language it runs ScreenshotUITests with scripts/test.sh ui (so on a Mac that can sign
# the app, and with the same Xcode build settings as the other UI tests). The test uses an
# identity and contacts of its own, never the person's: HIDE_UI_TEST_IDENTITY and
# HIDE_UI_TEST_CONTACTS, and the language is pinned for that launch only. It keeps a capture of
# the window, 1280 × 800 points, for each screen as an attachment of the test; the script exports
# them from the results and compose.swift puts each on a canvas of exactly 2880 × 1800 pixels.
#
# Why not capture the screen: this Mac's is 1920 × 1080 and not Retina, so no capture of it could
# be 2880 × 1800. A capture of the window alone is scaled up to fill the canvas (1.9 times on this
# Mac, where the window has 1x pixels, and about 1.0 on a Retina one). The captures are 1x, so the
# text is softer than a Retina Mac's would be. The scale and the margins are compose.swift's.
#
# The PNGs land in OUT/<language>/NN-screen.png (01-hide, 02-hidden, 03-reveal, 04-contacts); the
# window captures and the test results stay in OUT/.work/ for a look. The UI test drives the
# screen: nothing else should be using the mouse and the keyboard, and the first run asks for
# permission to control the app. Set HIDE_DERIVED_DATA and CARGO_TARGET_DIR as for scripts/test.sh.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
[ $# -ge 1 ] || { sed -n 2,6p "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }
out=$(mkdir -p "$1" && cd "$1" && pwd)
shift
if [ $# -gt 0 ]; then languages=("$@"); else languages=(en es); fi
for language in "${languages[@]}"; do
  case "$language" in en|es) ;; *) echo "no screenshots in $language: en or es" >&2; exit 2 ;; esac
done

work="$out/.work"
mkdir -p "$work"
swiftc -O -o "$work/compose" "$here/compose.swift"

for language in "${languages[@]}"; do
  echo "== $language"
  results="$work/$language.xcresult"
  raw="$work/$language"
  rm -rf "$results" "$raw" "$out/$language"
  mkdir -p "$out/$language"
  TEST_RUNNER_SCREENSHOT_LANGUAGE="$language" "$root/scripts/test.sh" ui \
    -only-testing:HIDEUITests/ScreenshotUITests -resultBundlePath "$results"
  xcrun xcresulttool export attachments --path "$results" --output-path "$raw" > /dev/null

  # The manifest says which exported file is which attachment: «01-hide_0_<UUID>.png».
  python3 - "$raw" "$out/$language" "$work/compose" <<'PY'
import json, re, subprocess, sys
raw, out, compose = sys.argv[1:]
shots = {}
for test in json.load(open(f"{raw}/manifest.json")):
    for attachment in test["attachments"]:
        match = re.match(r"(\d\d-[a-z-]+)_\d+_", attachment["suggestedHumanReadableName"])
        if match:
            shots[match.group(1)] = attachment["exportedFileName"]
if len(shots) != 4:
    sys.exit(f"expected 4 screenshots, the test made {sorted(shots)}")
for name, file in sorted(shots.items()):
    subprocess.run([compose, f"{raw}/{file}", f"{out}/{name}.png"], check=True)
PY
  for file in "$out/$language"/*.png; do
    [ "$(sips -g pixelWidth -g pixelHeight "$file" | awk '/pixel/ { printf "%s ", $2 }')" = "2880 1800 " ] ||
      { echo "$file is not 2880 × 1800" >&2; exit 1; }
  done
done
find "$out" -name '*.png' -not -path '*/.work/*' | sort
