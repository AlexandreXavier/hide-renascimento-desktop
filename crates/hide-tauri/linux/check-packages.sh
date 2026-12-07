#!/bin/bash
# The .deb and the .rpm of HIDE para Linux, read, and the .deb installed, reinstalled and removed on
# this Ubuntu; then each installed on a distribution of its own in a container: the .deb on
# Debian 12, the .rpm on the latest Fedora. The release workflow runs it on ubuntu-22.04 (#34).
#
#   crates/hide-tauri/linux/check-packages.sh DEB RPM IMAGE.PNG VERSION
#
# Needs sudo, docker, rpm, desktop-file-utils, xvfb and dbus. Fails at the first thing that is not
# as it should be.
#
# It installs and removes HIDE and writes contacts of its own in ~/.local/share/hide, where a
# person's are: it runs only on a CI runner, which GitHub Actions marks with GITHUB_ACTIONS=true.
set -euo pipefail

if [ "${GITHUB_ACTIONS:-}" != true ]; then
  echo "$(basename "$0") runs only on a CI runner (GITHUB_ACTIONS=true): it installs HIDE and replaces the contacts of whoever runs it" >&2
  exit 1
fi

deb=$(realpath "$1"); rpm=$(realpath "$2"); image=$(realpath "$3"); version=$4
binary=/usr/bin/hide-tauri
desktop=/usr/share/applications/HIDE.desktop

ok() { echo "ok: $*"; }
fail() { echo "FAILED: $*" >&2; exit 1; }

# --- The .deb, read ---
field() { dpkg-deb --field "$deb" "$1"; }
[ "$(field Package)" = hide ] || fail "the .deb is the package hide, not $(field Package)"
[ "$(field Version)" = "$version" ] || fail "the .deb is version $version, not $(field Version)"
[ "$(field Architecture)" = amd64 ] || fail "the .deb is for amd64"
ok "the .deb is hide $version for amd64"
depends=$(field Depends)
for package in libwebkit2gtk-4.1-0 libgtk-3-0; do
  [[ ", $depends," == *", $package"[,\ ]* ]] || fail "the .deb depends on $package: $depends"
done
# The identity goes to the Secret Service over D-Bus, in Rust (ADR-0008): nothing links libsecret.
[[ "$depends" != *libsecret* ]] || fail "the .deb does not depend on libsecret, which nothing uses: $depends"
ok "the .deb depends on WebKitGTK 4.1 and GTK 3, and not on libsecret: $depends"
# A Secret Service for the identity is recommended, never required: without one HIDE still hides
# and reveals open messages (ADR-0008).
[[ ", $(field Recommends)," == *", gnome-keyring,"* ]] || fail "the .deb recommends gnome-keyring: $(field Recommends)"
[[ "$depends" != *gnome-keyring* ]] || fail "the .deb does not require gnome-keyring"
ok "the .deb recommends gnome-keyring without requiring it"

# --- The .deb, installed: the system's own packages are pulled in, and nothing is missing ---
sudo apt-get install -y "$deb" > /dev/null
echo "the .deb installs:"; dpkg -L hide | sed 's/^/  /'
[ -x "$binary" ] || fail "$binary is installed"
missing=$(ldd "$binary" | grep 'not found' || true)
[ -z "$missing" ] || fail "every library of $binary is installed: $missing"
ok "$binary is installed with every library it links to"

desktop-file-validate "$desktop" || fail "$desktop is a valid desktop entry"
entry() { grep -E "^$1=" "$desktop" | head -1 | cut -d = -f 2-; }
[ "$(entry Name)" = HIDE ] || fail "the menu shows HIDE, not $(entry Name)"
[ "$(entry Exec)" = "hide-tauri %F" ] || fail "the entry opens the files it is given: $(entry Exec)"
for type in image/png image/jpeg; do
  [[ ";$(entry MimeType);" == *";$type;"* ]] || fail "the entry declares $type: $(entry MimeType)"
done
ok "HIDE.desktop declares image/png and image/jpeg"
for type in image/png image/jpeg; do
  grep -q "^$type=.*HIDE.desktop" /usr/share/applications/mimeinfo.cache ||
    fail "«Abrir com» offers HIDE for $type (mimeinfo.cache)"
done
# The default app of a type is in a mimeapps.list, which the package leaves alone.
if grep -rqs HIDE.desktop /usr/share/applications/mimeapps.list /etc/xdg/mimeapps.list \
  /usr/share/applications/defaults.list "$HOME/.config/mimeapps.list"; then
  fail "the package makes HIDE the default app of a type"
fi
ok "«Abrir com» offers HIDE for PNG and JPEG, and HIDE is the default for neither"
ls /usr/share/icons/hicolor/*/apps/hide-tauri.png > /dev/null || fail "the icon is installed"
ok "the icon is installed"

# The app, run for 8 seconds with the arguments $1 on a screen of its own, stays open; then the
# number of colours on that screen. The screenshot is kept out of the folders looked at below.
screen=$(mktemp --suffix=.png -p "${RUNNER_TEMP:-$PWD}")
colours() {
  dbus-run-session -- xvfb-run -a -s "-screen 0 1280x1024x24" bash -c "
    $binary $1 & app=\$!
    sleep 8
    kill -0 \$app || exit 1
    import -window root '$screen'
    kill \$app" > /dev/null || return 1
  identify -format %k "$screen"
}

# The app starts with an image, as «Abrir com» starts it, and stays open. It reveals the image's
# message and shows the image beside it: the screen has many more colours than without the image,
# for a window whose page did not load would show neither.
without=$(colours "") || fail "HIDE starts and stays open"
before=$(mktemp)
with=$(colours "'$image'") || fail "HIDE starts with an image and stays open"
ok "HIDE starts with an image and stays open"
[ "$with" -gt $((without + 1000)) ] ||
  fail "the window shows the image it opened: $with colours, $without without it"
ok "the window shows the image it opened: $with colours, $without without it"
rm -f "$screen"

# «Nada de dados no disco»: the webview is incognito, an ephemeral WebKitGTK context in memory, and
# the files of WebKit's own (salts, HSTS) are in the session's runtime folder, in memory
# (src/webview_data.rs). In the folders where WebKitGTK would keep the app's data and caches
# (Tauri's, and its own by the program's name) there is no file, and no file written while the app
# ran holds the message it revealed (IMAGE.PNG is the HIDE web's aberta.png: «Mensagem aberta — …»)
# nor the image.
for folder in "$HOME/.local/share/uk.hideapp.hide" "$HOME/.cache/uk.hideapp.hide" \
  "$HOME/.local/share/hide-tauri" "$HOME/.cache/hide-tauri"; do
  kept=$(find "$folder" -type f 2> /dev/null || true)
  [ -z "$kept" ] || fail "the webview keeps nothing in $folder: $kept"
done
written=$(mktemp)
find "$HOME/.local" "$HOME/.cache" "$HOME/.config" /tmp /var/tmp ${XDG_RUNTIME_DIR:+"$XDG_RUNTIME_DIR"} \
  -xdev -type f -newer "$before" 2> /dev/null | grep -vxF -e "$before" -e "$written" > "$written" || true
echo "written while HIDE ran:"; sed 's/^/  /' "$written"
python3 -I -c '
import sys
image = open(sys.argv[1], "rb").read()
text = "Mensagem aberta"
needles = [text.encode("utf-8"), text.encode("utf-16-le"), image[2000:2064]]
found = []
for path in open(sys.argv[2]).read().splitlines():
    try:
        data = open(path, "rb").read()
    except OSError:
        continue
    if any(needle in data for needle in needles):
        found.append(path)
print("\n".join(found))
sys.exit(1 if found else 0)
' "$image" "$written" || fail "no file written while HIDE ran holds the message or the image"
rm -f "$before" "$written"
ok "the webview keeps nothing on disk: no folder of its own, and nothing of the message or the image"

# --- Updating and removing keep the contacts ---
contacts="$HOME/.local/share/hide/contactos.json"
mkdir -p "$(dirname "$contacts")"
printf '{"contactos":[{"nome":"Ana"}]}' > "$contacts"
sudo apt-get install -y --reinstall "$deb" > /dev/null
[ -x "$binary" ] || fail "$binary is there after reinstalling"
sudo apt-get remove -y hide > /dev/null
[ ! -e "$binary" ] && [ ! -e "$desktop" ] || fail "removing the package removes the app and its entry"
[ "$(cat "$contacts")" = '{"contactos":[{"nome":"Ana"}]}' ] || fail "the contacts are kept"
ok "reinstalling and removing the .deb keep the contacts"

# --- The .rpm, read ---
query() { rpm -qp --queryformat "$1" "$rpm" 2> /dev/null; }
[ "$(query '%{NAME} %{VERSION} %{RELEASE} %{ARCH}')" = "hide $version 1 x86_64" ] ||
  fail "the .rpm is hide $version-1 for x86_64, not $(query '%{NAME} %{VERSION} %{RELEASE} %{ARCH}')"
requires=$(rpm -qpR "$rpm" 2> /dev/null)
for library in 'libwebkit2gtk-4.1.so.0()(64bit)' 'libgtk-3.so.0()(64bit)'; do
  grep -qxF "$library" <<< "$requires" || fail "the .rpm requires $library: $requires"
done
! grep -q libsecret <<< "$requires" || fail "the .rpm does not require libsecret, which nothing uses: $requires"
ok "the .rpm is hide $version and requires WebKitGTK 4.1 and GTK 3, and not libsecret"
rpm -qp --recommends "$rpm" 2> /dev/null | grep -qx gnome-keyring || fail "the .rpm recommends gnome-keyring"
! grep -q gnome-keyring <<< "$requires" || fail "the .rpm does not require gnome-keyring"
ok "the .rpm recommends gnome-keyring without requiring it"
files=$(rpm -qpl "$rpm" 2> /dev/null)
for file in "$binary" "$desktop"; do
  grep -qxF "$file" <<< "$files" || fail "the .rpm installs $file"
done
ok "the .rpm installs the app and its entry"

# --- Each installed on its distribution, with what that distribution's packages bring ---
linked='missing=$(ldd /usr/bin/hide-tauri | grep "not found" || true); [ -z "$missing" ] || { echo "$missing"; exit 1; }'
docker run --rm -v "$deb:/hide.deb:ro" debian:12 bash -c "
  apt-get update -qq && apt-get install -y -qq /hide.deb > /dev/null && $linked" ||
  fail "the .deb installs on Debian 12 with every library"
ok "the .deb installs on Debian 12 with every library"
docker run --rm -v "$rpm:/hide.rpm:ro" fedora:latest bash -c "
  cat /etc/fedora-release && dnf install -y -q /hide.rpm > /dev/null && $linked &&
  grep -qx 'MimeType=image/png;image/jpeg;\?' $desktop" ||
  fail "the .rpm installs on Fedora with every library, and its entry declares PNG and JPEG"
ok "the .rpm installs on Fedora with every library, and its entry declares PNG and JPEG"

echo "the packages of HIDE para Linux are as they should be"
