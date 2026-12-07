#!/bin/bash
# The notices of the third-party code in HIDE para Windows and HIDE para Linux,
# crates/hide-tauri/notices.txt, which «Acerca da HIDE» shows. HIDE para Mac has its own
# (scripts/notices.sh); this script never touches them.
#
# The notices hold, in this order:
#   - the crates compiled into the app on Windows or on Linux, written by cargo-about from the
#     locked dependencies with crates/hide-tauri/about.toml and scripts/notices-pc.hbs;
#   - the Rust standard library and the Unicode data in it;
#   - the npm packages the interface bundles: the dependencies of crates/hide-tauri/ui that are not
#     only for building it, from its package-lock.json and their own licence files;
#   - Tauri's GStreamer plugin, which Tauri's bundler puts in the Linux packages, and the crates
#     compiled into it, from its Cargo.lock (crates/hide-tauri/linux/gst-plugin-tauri).
# Of the network, only the licence files of the few packages that carry none are asked, from their
# repositories, at the commit each package names, checked by their SHA-256 (about.toml). It fails
# when the app ships code under a licence other than MIT, Apache, BSD, ISC, CC0 or Zlib, with the
# Unicode data the owner accepted (ADR-0006, about.toml).
#
#   scripts/notices-pc.sh           writes the notices again; it needs cargo-about 0.9.3, and
#                                   npm ci in crates/hide-tauri/ui
#   scripts/notices-pc.sh --check   fails when they are not those of what ships
#
# Next to the notices, crates/hide-tauri/notices.inputs records what they were written from.
# Without cargo-about, as on CI, --check compares that record: the crates in the app and in the
# plugin, the npm packages, about.toml, the template, this script, the toolchain, and the notices
# themselves. With cargo-about 0.9.3 it also writes the notices again and compares them.
#
# HIDE_CARGO_ABOUT names another cargo-about than the one in PATH or in ~/.cargo/bin.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
cd "$root"

notices=crates/hide-tauri/notices.txt
inputs=crates/hide-tauri/notices.inputs
config=crates/hide-tauri/about.toml
template=scripts/notices-pc.hbs
ui=crates/hide-tauri/ui
plugin=crates/hide-tauri/linux/gst-plugin-tauri
about_version=0.9.3
targets=(x86_64-pc-windows-msvc x86_64-unknown-linux-gnu)

fail() {
  echo "error: $*" >&2
  exit 1
}

# The crates compiled into `$1` (a package of the workspace, or a manifest with --manifest-path),
# one «name vVERSION» to a line, on any of the targets that follow. Left out are the build and
# development dependencies, the procedural macros with what only they use, which run while
# compiling, and what is in this repository.
compiled() {
  local which=$1 target all elsewhere
  shift
  all=$(for target in "$@"; do
    # shellcheck disable=SC2086
    cargo tree --locked $which -e normal,no-proc-macro --target "$target" --prefix none -f '{p}' \
      || exit 1
  done) || exit 1
  all=$(sed 's/ (\*)$//' <<< "$all" \
    | grep -v " (${root}/[^)]*)$" \
    | LC_ALL=C sort -u)
  # The notices of a crate from a folder or a git repository would need more than a version.
  elsewhere=$(grep ' (' <<< "$all" || true)
  [ -z "$elsewhere" ] || fail "only crates from crates.io can be in the notices, not: ${elsewhere}"
  echo "$all"
}

shipped() {
  compiled "-p hide-tauri" "${targets[@]}"
}

in_plugin() {
  compiled "--manifest-path ${plugin}/Cargo.toml" x86_64-unknown-linux-gnu
}

rust_version() {
  sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml
}

# The npm packages the interface bundles: those of package-lock.json that no build needs alone.
bundled() {
  node -e '
    const lock = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"));
    const names = Object.entries(lock.packages)
      .filter(([path, entry]) => path !== "" && !entry.dev)
      .map(([path, entry]) => `${path.replace(/^.*node_modules\//, "")} v${entry.version}`);
    console.log(names.sort().join("\n"));
  ' "${ui}/package-lock.json"
}

cargo_about() {
  if [ -n "${HIDE_CARGO_ABOUT:-}" ]; then
    echo "$HIDE_CARGO_ABOUT"
  else
    command -v cargo-about || echo "${CARGO_HOME:-$HOME/.cargo}/bin/cargo-about"
  fi
}

has_cargo_about() {
  local about
  about=$(cargo_about)
  [ -x "$about" ] && [ "$("$about" --version)" = "cargo-about ${about_version}" ]
}

sum() {
  local all
  all=$(shasum -a 256 < "$1")
  echo "${all%% *}  $1"
}

# The record of $notices written as the file $1 from the crates $2, the plugin's crates $3 and the
# npm packages $4.
record() {
  local file all
  echo "# Written by scripts/notices-pc.sh: what notices.txt was written from, and its SHA-256."
  echo "cargo-about ${about_version}"
  echo "rust $(rust_version)"
  for file in "$config" scripts/notices-pc.sh "$template" "${plugin}/Cargo.toml" "${plugin}/Cargo.lock"; do
    sum "$file"
  done
  all=$(shasum -a 256 < "$1")
  echo "${all%% *}  ${notices}"
  echo "# The crates in the app"
  echo "$2"
  echo "# The crates in Tauri's GStreamer plugin"
  echo "$3"
  echo "# The npm packages in the interface"
  echo "$4"
}

# The crates `$3`, locked in the file $4, rendered by cargo-about with the configuration $5 into
# the file $1, with $2 a folder to work in.
render() {
  local into=$1 work=$2 crates=$3 lock=$4 with=$5 about name version number=0 shim="$2/shipped"
  about=$(cargo_about)
  # cargo-about follows every dependency, procedural macros' too. So it is given a crate whose
  # dependencies are the ones shipped, at the locked versions, and looks no further.
  rm -rf "$shim"
  mkdir -p "$shim/src"
  : > "$shim/src/lib.rs"
  cp "$lock" "$shim/Cargo.lock"
  {
    printf '[package]\nname = "shipped"\nversion = "0.0.0"\nedition = "2024"\npublish = false\n\n[workspace]\n\n[dependencies]\n'
    while read -r name version; do
      number=$((number + 1))
      echo "d${number} = { package = \"${name}\", version = \"=${version#v}\", default-features = false }"
    done <<< "$crates"
    printf '\n[patch.crates-io]\n'
    printf 'iana-time-zone = { path = "%s/crates/stubs/iana-time-zone" }\n' "$root"
    printf 'option-ext = { path = "%s/crates/stubs/option-ext" }\n' "$root"
  } > "$shim/Cargo.toml"

  if ! "$about" generate --fail --config "$with" --manifest-path "$shim/Cargo.toml" \
    --output-file "$into" "$template" 2> "$work/said"; then
    cat "$work/said" >&2
    fail "cargo-about could not write the notices: see above"
  fi
  cat "$work/said" >&2
  # cargo-about only warns, and then leaves out what the clarification adds.
  ! grep -q "failed to validate all files specified in clarification" "$work/said" \
    || fail "a clarification of ${config} no longer matches its crate"

  while read -r name version; do
    grep -qxF "${name} ${version#v}" "$into" \
      || fail "cargo-about left ${name} ${version#v} out of the notices"
  done <<< "$crates"
}

# The Rust standard library, compiled into every Rust program, with the Unicode data in `core`.
standard_library() {
  cat << EOF
==============================
MIT License (MIT)

Rust standard library $(rust_version)
    https://github.com/rust-lang/rust
------------------------------

Copyright (c) The Rust Project Developers (see https://thanks.rust-lang.org)

$(mit_text)

==============================
Unicode License v3 (Unicode-3.0)

Rust standard library $(rust_version): the Unicode data in core
    https://github.com/rust-lang/rust
------------------------------

$(unicode_text)

EOF
}

mit_text() {
  cat << 'EOF'
Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
EOF
}

unicode_text() {
  cat << 'EOF'
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2024 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
EOF
}

# The notices of the npm packages $1, from the licence files npm ci put in the interface's
# node_modules. A package offered under several licences is listed under the first accepted one,
# MIT before Apache, as about.toml prefers them.
npm_notices() {
  node -e '
    const fs = require("fs");
    const path = require("path");
    const [modules, list] = process.argv.slice(1);
    const names = list.split("\n");
    // The order is the preference, as in about.toml.
    const accepted = ["MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "CC0-1.0", "Zlib"];
    const titles = {
      "MIT": "MIT License", "Apache-2.0": "Apache License 2.0", "BSD-2-Clause": "BSD 2-Clause \"Simplified\" License",
      "BSD-3-Clause": "BSD 3-Clause \"New\" or \"Revised\" License", "ISC": "ISC License",
      "CC0-1.0": "Creative Commons Zero v1.0 Universal", "Zlib": "zlib License",
    };
    // The licence file of each licence, as packages name them.
    const files = {
      "MIT": /^LICEN[CS]E[-_.]?MIT(\.(md|txt))?$/i, "Apache-2.0": /^LICEN[CS]E[-_.]?APACHE([-_.]?2\.0)?(\.(md|txt))?$/i,
    };
    for (const line of names.filter(Boolean)) {
      const [name, version] = line.split(" v");
      const folder = path.join(modules, name);
      let manifest;
      try {
        manifest = JSON.parse(fs.readFileSync(path.join(folder, "package.json"), "utf8"));
      } catch {
        console.error(`error: ${name} is not in ${modules}: run npm ci in crates/hide-tauri/ui`);
        process.exit(1);
      }
      if (manifest.version !== version) {
        console.error(`error: ${name} ${manifest.version} is installed, the lock file says ${version}: run npm ci`);
        process.exit(1);
      }
      const offered = String(manifest.license ?? "").replace(/[()]/g, "").split(/\s+OR\s+/);
      const licence = accepted.find((id) => offered.includes(id));
      if (licence === undefined) {
        console.error(`error: failed to satisfy license requirements: ${name} ${version} is under ${manifest.license}`);
        process.exit(1);
      }
      const all = fs.readdirSync(folder);
      const single = all.filter((file) => /^LICEN[CS]E(\.(md|txt))?$/i.test(file));
      const file = all.find((file) => files[licence]?.test(file)) ?? (offered.length === 1 ? single[0] : undefined);
      if (file === undefined) {
        console.error(`error: no licence text for the npm package ${name} ${version} (${licence})`);
        process.exit(1);
      }
      const text = fs.readFileSync(path.join(folder, file), "utf8").replace(/\r/g, "").trim();
      const repository = String(manifest.repository?.url ?? manifest.repository ?? "")
        .replace(/^git\+/, "").replace(/\.git$/, "");
      process.stdout.write("==============================\n");
      process.stdout.write(`${titles[licence]} (${licence})\n\n`);
      process.stdout.write(`${name} ${version} (npm)\n`);
      if (repository) process.stdout.write(`    ${repository}\n`);
      process.stdout.write("------------------------------\n\n");
      process.stdout.write(`${text}\n\n`);
    }
  ' "${ui}/node_modules" "$1"
}

# What Tauri's GStreamer plugin says of itself: its MIT licence, LICENSE-MIT of its repository at
# the tag whose binary Tauri's bundler downloads.
plugin_heading() {
  cat << EOF
==============================
In the Linux packages only: Tauri's GStreamer plugin, libgsttauriasset.so, and the crates compiled
into it. HIDE does not use it.
==============================
MIT License (MIT)

gst-plugin-tauri 0.0.2
    https://github.com/tauri-apps/tauri-gstreamer-plugin
------------------------------

MIT License

Copyright (c) 2017 - Present Tauri Apps Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

EOF
}

# The crates whose licence text is left to fill in fail the notices.
blanks() {
  local left
  left=$(awk '
    /^==============================$/ { header = 1; crates = ""; next }
    /^------------------------------$/ { header = 0; next }
    header && /^[^ ]/ { crates = crates " " $0 ";" }
    /<(year|copyright holders?|owner)>/ { print crates; crates = "" }
  ' "$1" | sort -u)
  [ -z "$left" ] || fail "a licence in the notices is left to fill in, of:${left}"
}

# Writes the notices into $1, a file. $2 is a folder to work in, $3 the crates in the app, $4 those
# in the plugin, $5 the npm packages.
write() {
  local into=$1 work=$2
  has_cargo_about \
    || fail "the notices are written with cargo-about ${about_version}: cargo install --locked --features cli cargo-about@${about_version}"
  [ -d "${ui}/node_modules" ] || fail "the npm notices are read from ${ui}/node_modules: run npm ci there"

  # The sources of both systems, and of the plugin.
  cargo fetch --locked
  cargo fetch --locked --manifest-path "${plugin}/Cargo.toml"

  render "$work/app" "$work" "$3" Cargo.lock "$config"
  # The plugin's crates take the same licences, and none of the app's exceptions.
  sed '/^\[/,$d' "$config" > "$work/plugin.toml"
  render "$work/plugin" "$work" "$4" "${plugin}/Cargo.lock" "$work/plugin.toml"
  {
    tr -d '\r' < "$work/app"
    standard_library
    npm_notices "$5"
    plugin_heading
    tr -d '\r' < "$work/plugin"
  } > "$into"
  blanks "$into"
}

case "$#:${1:-}" in
  0:) mode=write ;;
  1:--check) mode=check ;;
  *)
    sed -n 2,28p "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2 ;;
esac
work=$(mktemp -d "${TMPDIR:-/tmp}/hide-notices-pc.XXXXXX")
trap 'rm -rf "$work"' EXIT
crates=$(shipped)
plugin_crates=$(in_plugin)
packages=$(bundled)
count=$(wc -l <<< "$crates" | tr -d ' ')

if [ "$mode" = write ]; then
  write "$work/notices.txt" "$work" "$crates" "$plugin_crates" "$packages"
  cp "$work/notices.txt" "$notices"
  record "$notices" "$crates" "$plugin_crates" "$packages" > "$inputs"
  echo "${notices}: ${count} crates, the Rust standard library, the npm packages and the GStreamer plugin"
  exit
fi

stale="the notices are not those of what ships: run scripts/notices-pc.sh and commit ${notices} and ${inputs}"
[ -f "$notices" ] && [ -f "$inputs" ] || fail "$stale"
now=$(record "$notices" "$crates" "$plugin_crates" "$packages")
if ! difference=$(diff "$inputs" - <<< "$now"); then
  echo "$difference" >&2
  fail "$stale"
fi
if has_cargo_about && [ -d "${ui}/node_modules" ]; then
  write "$work/notices.txt" "$work" "$crates" "$plugin_crates" "$packages"
  if ! difference=$(diff "$notices" "$work/notices.txt"); then
    echo "$difference" >&2
    fail "$stale"
  fi
  echo "notices: written again from the ${count} crates in the app, and the same"
else
  echo "notices: those of the ${count} crates in the app, by their record; cargo-about ${about_version} and the interface's node_modules, which would write them again, are not both here"
fi
