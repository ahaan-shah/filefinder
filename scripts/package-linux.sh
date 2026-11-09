#!/bin/sh
# Builds the Linux release assets into dist/:
#   filefinder-<ver>-1-x86_64.pkg.tar.zst   the Arch package install.sh installs with pacman
#   filefinder-x86_64-unknown-linux-gnu.tar.gz   the same /usr tree, for other distributions
#   SHA256SUMS
# CI (.github/workflows/release.yml) runs this on a v* tag and publishes the release.
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)"
ARCH=x86_64
DIST="$ROOT/dist"

grep -q "^pkgver=$VERSION\$" "$ROOT/packaging/local/PKGBUILD" ||
    { echo "packaging/local/PKGBUILD pkgver doesn't match Cargo.toml ($VERSION)" >&2; exit 1; }

cd "$ROOT/packaging/local"
rm -rf pkg src ./*.pkg.tar.zst
# CI passes -s to install build dependencies; locally they are already here.
# shellcheck disable=SC2086
makepkg -f ${MAKEPKG_FLAGS:---nodeps}

rm -rf "$DIST"
mkdir -p "$DIST"
PKG="filefinder-$VERSION-1-$ARCH.pkg.tar.zst"
cp "$PKG" "$DIST/"
# The package's own tree, less pacman's metadata and alpm hook.
tar -czf "$DIST/filefinder-$ARCH-unknown-linux-gnu.tar.gz" -C pkg/filefinder \
    --exclude='./.PKGINFO' --exclude='./.BUILDINFO' --exclude='./.MTREE' \
    --exclude='./usr/share/libalpm' .
cd "$DIST"
sha256sum ./* | sed 's|  \./|  |' >SHA256SUMS
cat SHA256SUMS
