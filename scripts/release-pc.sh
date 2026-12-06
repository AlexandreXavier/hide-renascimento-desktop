#!/bin/bash
# Sends the installers of HIDE para Windows and HIDE para Linux to the site's private Vercel Blob,
# at the keys the /download serves them from.
#
#   scripts/release-pc.sh FOLDER             upload the three installers in FOLDER
#   scripts/release-pc.sh --dry-run FOLDER   only check them and print what the site needs
#   scripts/release-pc.sh --unsigned FOLDER  accept a setup.exe without a signature (a test of the
#                                            site before the signing ticket, #35; never a release)
#
# FOLDER is the artifact hide-pc-VERSION of the release workflow (.github/workflows/release-pc.yml),
# downloaded with `gh run download RUN -n hide-pc-VERSION -D FOLDER`: the three installers of the
# version in crates/hide-tauri/tauri.conf.json, and their SHA256SUMS. Each installer must be the
# one the workflow summed, and the setup.exe must be signed. Nothing is uploaded unless all three
# pass. A key already in the store is never replaced: a version on the site keeps its SHA-256.
# For each installer it prints the key, the size and the SHA-256, for src/lib/release.ts of the site.
# After the upload: docs/release-pc.md.
#
# Needs BLOB_READ_WRITE_TOKEN, the read-write token of the site's Blob store (never in the repo),
# and the Vercel CLI. VERCEL is the CLI it runs, for tests.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
usage() { echo "usage: scripts/release-pc.sh [--dry-run] [--unsigned] FOLDER" >&2; exit 2; }

dry_run=no
unsigned=no
folder=
for argument in "$@"; do
  case "$argument" in
    --dry-run) dry_run=yes ;;
    --unsigned) unsigned=yes ;;
    -*) usage ;;
    *) [ -z "$folder" ] || usage; folder=$argument ;;
  esac
done
[ -n "$folder" ] || usage
vercel=${VERCEL:-vercel}

version=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["version"])' \
  "$root/crates/hide-tauri/tauri.conf.json")

# What the release workflow names each installer, where the site keeps it, and what it is.
installers=(
  "HIDE_${version}_x64-setup.exe|desktop/windows|application/vnd.microsoft.portable-executable"
  "hide_${version}_amd64.deb|desktop/linux|application/vnd.debian.binary-package"
  "HIDE-${version}-1.x86_64.rpm|desktop/linux|application/x-rpm"
)

sha256() { shasum -a 256 "$1" | cut -d ' ' -f 1; }

# Whether the Windows executable $1 carries an Authenticode signature: a PKCS#7 block in the
# certificate table of its PE headers. Whether it is valid was checked by the workflow, on Windows.
signed() {
  python3 -I - "$1" <<'PY'
import struct, sys
data = open(sys.argv[1], "rb").read()
try:
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    assert data[:2] == b"MZ" and data[pe:pe + 4] == b"PE\0\0"
    optional = pe + 24
    directories = {0x10B: 96, 0x20B: 112}[struct.unpack_from("<H", data, optional)[0]]
    assert struct.unpack_from("<I", data, optional + directories - 4)[0] > 4
    offset, size = struct.unpack_from("<II", data, optional + directories + 4 * 8)
    assert size >= 8 and offset + size <= len(data)
    assert struct.unpack_from("<H", data, offset + 6)[0] == 2  # WIN_CERT_TYPE_PKCS_SIGNED_DATA
except Exception:
    sys.exit(1)
PY
}

[ -f "$folder/SHA256SUMS" ] || { echo "$folder has no SHA256SUMS" >&2; exit 1; }
echo "HIDE para Windows and HIDE para Linux $version"
for installer in "${installers[@]}"; do
  IFS='|' read -r name place _ <<< "$installer"
  file="$folder/$name"
  [ -f "$file" ] || { echo "$folder has no $name" >&2; exit 1; }
  summed=$(awk -v name="$name" '$2 == name || $2 == "*" name { print $1 }' "$folder/SHA256SUMS")
  sum=$(sha256 "$file")
  [ "$sum" = "$summed" ] || { echo "$name is not the installer SHA256SUMS lists" >&2; exit 1; }
  size=$(awk -v bytes="$(wc -c < "$file")" 'BEGIN { printf "%.1f MB", bytes / 1000000 }')
  line="$place/$name  $size  $sum"
  if [[ "$name" == *.exe ]]; then
    if signed "$file"; then
      line="$line  signed"
    elif [ "$unsigned" = yes ]; then
      line="$line  NOT SIGNED"
    else
      echo "$name is not signed: the release workflow signs it once #35 is done (--unsigned to test the site)" >&2
      exit 1
    fi
  fi
  echo "$line"
done
[ "$dry_run" = yes ] && exit 0

[ -n "${BLOB_READ_WRITE_TOKEN:-}" ] ||
  { echo "BLOB_READ_WRITE_TOKEN, the read-write token of the Blob store of the site, is not set" >&2; exit 1; }
for installer in "${installers[@]}"; do
  IFS='|' read -r name place type <<< "$installer"
  "$vercel" blob put "$folder/$name" --pathname "$place/$name" --access private \
    --content-type "$type" --rw-token "$BLOB_READ_WRITE_TOKEN"
done
echo "uploaded HIDE para Windows and HIDE para Linux $version: next steps in docs/release-pc.md"
