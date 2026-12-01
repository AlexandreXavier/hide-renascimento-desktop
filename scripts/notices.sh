#!/bin/bash
# The notices of the third-party code in the app, crates/hide-app/notices.txt, which «Acerca da
# HIDE» shows. cargo-about writes them from the locked dependencies, with about.toml and
# scripts/notices.hbs, without asking anything of the network about licences. It fails when the app
# ships a crate under a licence other than MIT, Apache, BSD or CC0 (about.toml).
#
#   scripts/notices.sh           writes the notices again; it needs cargo-about 0.9.3
#   scripts/notices.sh --check   fails when they are not those of what ships (scripts/test.sh core)
#
# Next to the notices, crates/hide-app/notices.inputs records what they were written from. Without
# cargo-about, as on CI, --check compares that record: the crates in the app, about.toml, the
# template, this script, the toolchain, and the notices themselves. With cargo-about 0.9.3 it also
# writes the notices again and compares them.
#
# HIDE_CARGO_ABOUT names another cargo-about than the one in PATH or in ~/.cargo/bin.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
cd "$root"

notices=crates/hide-app/notices.txt
inputs=crates/hide-app/notices.inputs
about_version=0.9.3
targets=(aarch64-apple-darwin x86_64-apple-darwin)

fail() {
  echo "error: $*" >&2
  exit 1
}

# The crates in the app, on either architecture, one «name vVERSION» to a line. Left out are the
# build and development dependencies, the procedural macros with what only they use, which run
# while compiling, and HIDE's own crates.
shipped() {
  local target all elsewhere
  all=$(for target in "${targets[@]}"; do
    cargo tree --locked -p hide-app -e normal,no-proc-macro --target "$target" --prefix none -f '{p}' \
      || exit 1
  done) || exit 1
  all=$(sed 's/ (\*)$//' <<< "$all" \
    | grep -v -e " (${root}/crates/hide-[a-z]*)$" -e " (${root}/crates/stubs/[^)]*)$" \
    | LC_ALL=C sort -u)
  # The notices of a crate from a folder or a git repository would need more than a version.
  elsewhere=$(grep ' (' <<< "$all" || true)
  [ -z "$elsewhere" ] || fail "only crates from crates.io can be in the notices, not: ${elsewhere}"
  echo "$all"
}

rust_version() {
  sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml
}

cargo_about() {
  if [ -n "${HIDE_CARGO_ABOUT:-}" ]; then
    echo "$HIDE_CARGO_ABOUT"
  else
    command -v cargo-about || echo "$HOME/.cargo/bin/cargo-about"
  fi
}

has_cargo_about() {
  local about
  about=$(cargo_about)
  [ -x "$about" ] && [ "$("$about" --version)" = "cargo-about ${about_version}" ]
}

# The record of $notices written as the file $1 from the crates $2.
record() {
  local file sum
  echo "# Written by scripts/notices.sh: what notices.txt was written from, and its SHA-256."
  echo "cargo-about ${about_version}"
  echo "rust $(rust_version)"
  for file in about.toml scripts/notices.sh scripts/notices.hbs; do
    shasum -a 256 "$file"
  done
  sum=$(shasum -a 256 < "$1")
  echo "${sum%% *}  ${notices}"
  echo "$2"
}

# The crates of the objc2 project carry no licence file, so cargo-about gives them the MIT text with
# the names left to fill in. Their repository states no copyright line either (the template quotes
# its LICENSE.md), so that line is left out, for them alone: any other crate whose text is left to
# fill in fails the notices. Reads cargo-about's output and writes it without the line.
fill_in() {
  awk '
    /^==============================$/ { header = 1; title = 1; others = ""; print; next }
    /^------------------------------$/ { header = 0 }
    header && !/^=/ && !/^ / && !/^$/ {
      if (title) title = 0
      else if ($0 !~ /^(block2|dispatch2|objc2(-[a-z0-9-]+)?) [0-9]/) others = others " " $0 ";"
    }
    $0 == "Copyright (c) <year> <copyright holders>" {
      if (others != "") {
        print "error: no licence text for a crate outside the objc2 project:" others > "/dev/stderr"
        exit 1
      }
      skip = 1
      next
    }
    skip { skip = 0; if ($0 == "") next }
    { print }
  '
}

# Writes the notices into $1, a file. $2 is a folder to work in, $3 the crates in the app.
write() {
  local into=$1 work=$2 crates=$3
  local about name version number=0 shim="$2/shipped"
  has_cargo_about \
    || fail "the notices are written with cargo-about ${about_version}: cargo install --locked --features cli cargo-about@${about_version}"
  about=$(cargo_about)

  # The sources of both architectures, so that cargo-about can run offline.
  cargo fetch --locked

  # cargo-about follows every dependency, procedural macros' too. So it is given a crate whose
  # dependencies are the ones in the app, at the locked versions, and looks no further.
  mkdir -p "$shim/src"
  : > "$shim/src/lib.rs"
  cp Cargo.lock "$shim/Cargo.lock"
  {
    printf '[package]\nname = "shipped"\nversion = "0.0.0"\nedition = "2024"\npublish = false\n\n[workspace]\n\n[dependencies]\n'
    while read -r name version; do
      number=$((number + 1))
      echo "d${number} = { package = \"${name}\", version = \"=${version#v}\", default-features = false }"
    done <<< "$crates"
    printf '\n[patch.crates-io]\niana-time-zone = { path = "%s/crates/stubs/iana-time-zone" }\n' "$root"
  } > "$shim/Cargo.toml"

  if ! "$about" generate --offline --fail --config about.toml --manifest-path "$shim/Cargo.toml" \
    --output-file "$work/rendered" scripts/notices.hbs 2> "$work/said"; then
    cat "$work/said" >&2
    fail "cargo-about could not write the notices: see above"
  fi
  cat "$work/said" >&2
  # cargo-about only warns, and then leaves out what the clarification adds.
  ! grep -q "failed to validate all files specified in clarification" "$work/said" \
    || fail "a clarification of about.toml no longer matches its crate"

  while read -r name version; do
    grep -qxF "${name} ${version#v}" "$work/rendered" \
      || fail "cargo-about left ${name} ${version#v} out of the notices"
  done <<< "$crates"

  tr -d '\r' < "$work/rendered" | fill_in | sed "s/@RUST_VERSION@/$(rust_version)/" > "$into"
  ! grep -qE '<(year|copyright holders?|owner)>' "$into" \
    || fail "a licence in the notices is left to fill in"
}

case "$#:${1:-}" in
  0:) mode=write ;;
  1:--check) mode=check ;;
  *)
    sed -n 2,15p "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2 ;;
esac
work=$(mktemp -d "${TMPDIR:-/tmp}/hide-notices.XXXXXX")
trap 'rm -rf "$work"' EXIT
crates=$(shipped)
count=$(wc -l <<< "$crates" | tr -d ' ')

if [ "$mode" = write ]; then
  write "$work/notices.txt" "$work" "$crates"
  cp "$work/notices.txt" "$notices"
  record "$notices" "$crates" > "$inputs"
  echo "${notices}: ${count} crates and the Rust standard library"
  exit
fi

stale="the notices are not those of what ships: run scripts/notices.sh and commit ${notices} and ${inputs}"
[ -f "$notices" ] && [ -f "$inputs" ] || fail "$stale"
now=$(record "$notices" "$crates")
if ! difference=$(diff "$inputs" - <<< "$now"); then
  echo "$difference" >&2
  fail "$stale"
fi
if has_cargo_about; then
  write "$work/notices.txt" "$work" "$crates"
  if ! difference=$(diff "$notices" "$work/notices.txt"); then
    echo "$difference" >&2
    fail "$stale"
  fi
  echo "notices: written again from the ${count} crates in the app, and the same"
else
  echo "notices: those of the ${count} crates in the app, by their record; cargo-about ${about_version}, which would write them again, is not installed"
fi
