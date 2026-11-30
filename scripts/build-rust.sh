#!/bin/bash
# The Xcode build phase «Rust»: builds hide-app's static library for each architecture Xcode
# builds (arm64, x86_64 or both) with the toolchain of rust-toolchain.toml, and joins them with
# lipo into $DERIVED_FILE_DIR/rust/libhide_app.a, which the app target links.
#
# Honours CARGO_TARGET_DIR. Run by Xcode only: it reads Xcode's ARCHS, CONFIGURATION, SRCROOT,
# DERIVED_FILE_DIR and MACOSX_DEPLOYMENT_TARGET.
set -euo pipefail

# Xcode's script environment does not have rustup's PATH.
export PATH="$HOME/.cargo/bin:$PATH"
# 12.0, from the build setting: rustc's own default would be older (x86_64) or newer (arm64).
export MACOSX_DEPLOYMENT_TARGET

cd "$SRCROOT"
target_dir=${CARGO_TARGET_DIR:-$SRCROOT/target}
if [ "$CONFIGURATION" = "Debug" ]; then
  profile=debug
  release=()
else
  profile=release
  release=(--release)
fi

libraries=()
for arch in $ARCHS; do
  case "$arch" in
    arm64) triple=aarch64-apple-darwin ;;
    x86_64) triple=x86_64-apple-darwin ;;
    *) echo "error: no Rust target for the architecture $arch" >&2; exit 1 ;;
  esac
  cargo build ${release[@]+"${release[@]}"} --locked -p hide-app --target "$triple"
  libraries+=("$target_dir/$triple/$profile/libhide_app.a")
done

mkdir -p "$DERIVED_FILE_DIR/rust"
xcrun lipo -create "${libraries[@]}" -output "$DERIVED_FILE_DIR/rust/libhide_app.a"
