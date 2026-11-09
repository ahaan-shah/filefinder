#!/bin/sh
# filefinder installer for Linux.
#
# While the repository is private (uses your `gh` login):
#
#   gh api -H 'Accept: application/vnd.github.raw' repos/ahaan-shah/filefinder/contents/install.sh | sh
#
# Once it is public:
#
#   curl -fsSL https://raw.githubusercontent.com/ahaan-shah/filefinder/main/install.sh | sh
#
# To uninstall (your settings are kept): append `-s -- --uninstall` to `sh`.
#
# filefinder ships helper tools, D-Bus services and translations at fixed /usr paths, so it
# installs system-wide: on Arch through pacman (which also pulls in its dependencies), elsewhere
# by unpacking the same files under /usr. Both ask for sudo.
#
# Environment:
#   FILEFINDER_VERSION   install a specific version (e.g. 0.1.0) instead of the latest
#   FILEFINDER_BASE_URL  download from a mirror instead of GitHub releases
set -eu

REPO="ahaan-shah/filefinder"
VERSION="${FILEFINDER_VERSION:-latest}"
VERSION="${VERSION#v}"

say() { printf '\033[1;33mfilefinder\033[0m %s\n' "$*"; }
die() { printf '\033[1;31merror\033[0m %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "this installer needs '$1'"; }

[ "$(uname -s)" = Linux ] || die "filefinder is Linux-only for now"

SUDO=""
if [ "$(id -u)" -ne 0 ]; then
    need sudo
    SUDO="sudo"
fi

MANIFEST="/usr/share/filefinder/.installed-files"

uninstall() {
    if command -v pacman >/dev/null 2>&1 && pacman -Q filefinder >/dev/null 2>&1; then
        $SUDO pacman -R filefinder
    elif [ -f "$MANIFEST" ]; then
        # Files first, then the directories they left empty.
        $SUDO sh -c "grep -v '/\$' '$MANIFEST' | while read -r f; do rm -f \"/\$f\"; done; rm -f '$MANIFEST'"
        $SUDO rm -rf /usr/share/filefinder /usr/lib/filefinder
    else
        die "filefinder isn't installed"
    fi
    command -v update-desktop-database >/dev/null 2>&1 && $SUDO update-desktop-database -q /usr/share/applications || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 && $SUDO gtk-update-icon-cache -q -t /usr/share/icons/hicolor 2>/dev/null || true
    say "uninstalled"
    say "your settings are still in ${XDG_CONFIG_HOME:-$HOME/.config}/filefinder (delete it to remove those too)"
}

case "${1:-}" in
"") ;;
--uninstall)
    uninstall
    exit 0
    ;;
*) die "unknown option: $1 (the only option is --uninstall)" ;;
esac

case "$(uname -m)" in
x86_64 | amd64) ARCH=x86_64 ;;
*) die "unsupported architecture: $(uname -m) (only x86_64 builds are published so far)" ;;
esac

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT INT TERM

# The private repository is reachable through an authenticated `gh`; a public one through plain curl.
use_gh() {
    [ -z "${FILEFINDER_BASE_URL:-}" ] && command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1
}

if use_gh; then
    if [ "$VERSION" = latest ]; then
        TAG="$(gh release view -R "$REPO" --json tagName -q .tagName)" || die "couldn't find a release of $REPO"
    else
        TAG="v$VERSION"
    fi
    fetch() {
        say "downloading $1"
        gh release download "$TAG" -R "$REPO" -p "$1" -D "$TMP" --clobber || die "couldn't download $1 from $TAG"
    }
else
    need curl
    if [ "$VERSION" = latest ]; then
        BASE="https://github.com/$REPO/releases/latest/download"
    else
        BASE="https://github.com/$REPO/releases/download/v$VERSION"
    fi
    BASE="${FILEFINDER_BASE_URL:-$BASE}"
    fetch() {
        say "downloading $1"
        curl -fL --progress-bar "$BASE/$1" -o "$TMP/$1" ||
            die "couldn't download $BASE/$1 (if the repository is private, install and log in to gh first)"
    }
fi

verify() {
    expected="$(grep " $1\$" "$TMP/SHA256SUMS" | cut -d' ' -f1)"
    [ -n "$expected" ] || die "no checksum for $1"
    actual="$(sha256sum "$TMP/$1" | cut -d' ' -f1)"
    [ "$expected" = "$actual" ] || die "checksum mismatch for $1"
    say "checksum ok"
}

fetch SHA256SUMS

if command -v pacman >/dev/null 2>&1; then
    PKG="$(grep -o "filefinder-[0-9][^ ]*-$ARCH\.pkg\.tar\.zst" "$TMP/SHA256SUMS" | head -n1)"
    [ -n "$PKG" ] || die "this release has no Arch package"
    fetch "$PKG"
    verify "$PKG"
    say "installing with pacman (pulls in dependencies)"
    $SUDO pacman -U --needed "$TMP/$PKG"
else
    ASSET="filefinder-$ARCH-unknown-linux-gnu.tar.gz"
    fetch "$ASSET"
    verify "$ASSET"
    mkdir "$TMP/root"
    tar -xzf "$TMP/$ASSET" -C "$TMP/root"
    say "installing under /usr"
    (cd "$TMP/root" && find usr -type f -o -type l) >"$TMP/root/manifest"
    $SUDO cp -a "$TMP/root/usr/." /usr/
    $SUDO install -Dm644 "$TMP/root/manifest" "$MANIFEST"
    command -v update-desktop-database >/dev/null 2>&1 && $SUDO update-desktop-database -q /usr/share/applications || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 && $SUDO gtk-update-icon-cache -q -t /usr/share/icons/hicolor 2>/dev/null || true
    say "installed. filefinder needs these at runtime (install them with your package manager):"
    say "  bubblewrap gvfs udisks2 ripgrep bat jq mpv poppler-glib libheif vulkan loader + driver, wl-clipboard"
fi

say "run it with: filefinder (or open Filefinder from your app menu)"
