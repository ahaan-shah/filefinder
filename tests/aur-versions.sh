#!/usr/bin/env bash
# tools/filefinder-aur-versions is checked here from saved RPC replies, so no network is needed.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
repo=$PWD
tool=$PWD/tools/filefinder-aur-versions
checks=0
failed=0
check() {
    checks=$((checks + 1))
    if [ "$2" = "$3" ]; then printf 'ok   %s\n' "$1"; else printf 'FAIL %s: expected [%s] got [%s]\n' "$1" "$2" "$3"; failed=$((failed + 1)); fi
}

# The wanted pkgrel comes from a real commit, so the early cases run inside a pkgrel 1 checkout.
pbox=$(mktemp -d "${TMPDIR:-/tmp}/filefinder-aurpass.XXXXXX") || exit 1
trap 'rm -rf -- "$pbox"' EXIT
mkdir -p "$pbox/packaging/filefinder" "$pbox/packaging/filefinder-bin" || exit 1
printf 'pkgname=filefinder\npkgver=0.3.7\npkgrel=1\n' > "$pbox/packaging/filefinder/PKGBUILD"
printf 'pkgname=filefinder-bin\npkgver=0.3.7\npkgrel=1\n' > "$pbox/packaging/filefinder-bin/PKGBUILD"
(cd "$pbox" && git init -q -b main . && git config user.name GM \
  && git config user.email gianmarcomorales@icloud.com && git add . && git commit -qm seed) || exit 1
psha=$(git -C "$pbox" rev-parse HEAD) || exit 1
pshort=${psha:0:7}
printf '{"version":5,"type":"multiinfo","resultcount":3,"results":[{"Name":"filefinder","Version":"0.3.7-1"},{"Name":"filefinder-bin","Version":"0.3.7-1"},{"Name":"filefinder-git","Version":"0.3.7.r0.g%s-1"}]}' "$pshort" > "$pbox/pass.json"

out=$(cd "$pbox" && "$tool" --json "$pbox/pass.json" 0.3.7 "$psha" 2>&1)
status=$?
check "the pass fixture exits 0" "0" "$status"
check "the pass fixture prints one line per package" "3" "$(printf '%s\n' "$out" | grep -c ': ok ')"

for pkg in filefinder filefinder-bin filefinder-git; do
    # Each case mismatches only on the package it names, so filefinder-git matches the fresh commit.
    sed "s/gabc1234/g$pshort/" "$repo/tests/aur-versions-mismatch-${pkg//-/}.json" > "$pbox/mismatch-$pkg.json" || exit 1
    out=$(cd "$pbox" && "$tool" --json "$pbox/mismatch-$pkg.json" 0.3.7 "$psha" 2>&1)
    status=$?
    check "the $pkg mismatch exits nonzero" "1" "$status"
    check "only $pkg mismatches" "$pkg" "$(printf '%s\n' "$out" | grep ': MISMATCH ' | cut -d: -f1)"
done
out=$(cd "$pbox" && "$tool" --json "$pbox/mismatch-filefinder-bin.json" 0.3.7 "$psha" 2>&1)
check "the missing package is named" "filefinder-bin: MISMATCH missing from the AUR reply, want 0.3.7-1" "$(printf '%s\n' "$out" | grep '^filefinder-bin:')"
out=$(cd "$pbox" && "$tool" --json "$repo/tests/aur-versions-mismatch-filefindergit.json" 0.3.7 "$psha" 2>&1)
check "the stale filefinder-git line names both versions" "filefinder-git: MISMATCH got 0.3.6.r0.g98404bc-1, want 0.3.7.r0.g$pshort-1" "$(printf '%s\n' "$out" | grep '^filefinder-git:')"

# A rebuild keeps its pkgrel above 1, so the wanted versions come from the tag's own PKGBUILDs.
rbox=$(mktemp -d "${TMPDIR:-/tmp}/filefinder-aurrebuild.XXXXXX") || exit 1
trap 'rm -rf -- "$pbox" "$rbox"' EXIT
mkdir -p "$rbox/packaging/filefinder" "$rbox/packaging/filefinder-bin" || exit 1
printf 'pkgname=filefinder\npkgver=0.3.7\npkgrel=2\n' > "$rbox/packaging/filefinder/PKGBUILD"
printf 'pkgname=filefinder-bin\npkgver=0.3.7\npkgrel=2\n' > "$rbox/packaging/filefinder-bin/PKGBUILD"
(cd "$rbox" && git init -q -b main . && git config user.name GM \
  && git config user.email gianmarcomorales@icloud.com && git add . && git commit -qm rebuild) || exit 1
rsha=$(git -C "$rbox" rev-parse HEAD) || exit 1
rshort=${rsha:0:7}
printf '{"version":5,"type":"multiinfo","resultcount":3,"results":[{"Name":"filefinder","Version":"0.3.7-2"},{"Name":"filefinder-bin","Version":"0.3.7-2"},{"Name":"filefinder-git","Version":"0.3.7.r0.g%s-1"}]}' "$rshort" > "$rbox/rebuild.json"
out=$(cd "$rbox" && "$tool" --json "$rbox/rebuild.json" 0.3.7 "$rsha" 2>&1)
status=$?
check "a pkgrel 2 rebuild expects its own pkgrel" "0" "$status"
check "the rebuild prints one line per package" "3" "$(printf '%s\n' "$out" | grep -c ': ok ')"

tools/filefinder-aur-versions >/dev/null 2>&1; check "no args exits 2" "2" "$?"
out=$(cd "$pbox" && "$tool" --json "$pbox/pass.json" 0.3 "$psha" 2>&1)
status=$?
check "a short version exits 2 with its diagnostic" "2:filefinder-aur-versions: '0.3' is not X.Y.Z" "$status:$out"
tools/filefinder-aur-versions --json tests/aur-versions-pass.json 0.3.7 abc >/dev/null 2>&1; check "a short commit exits 2" "2" "$?"
tools/filefinder-aur-versions --json tests/aur-versions-pass.json 0.3.7 abc1234zz >/dev/null 2>&1; check "a non-hex commit tail exits 2" "2" "$?"
out=$(cd "$pbox" && "$tool" --json "$repo/tests/does-not-exist.json" 0.3.7 "$psha" 2>&1)
check "a missing reply exits 2" "2" "$?"

# An unreadable commit fails closed instead of falling back to pkgrel 1.
badrel=deadbeef0000000
out=$(cd "$pbox" && "$tool" --json "$pbox/pass.json" 0.3.7 "$badrel" 2>&1)
status=$?
check "an unreadable commit exits 2" "2" "$status"
check "the unreadable commit names itself and its PKGBUILD" "filefinder-aur-versions: cannot read pkgrel from packaging/filefinder/PKGBUILD at $badrel" "$(printf '%s\n' "$out" | grep '^filefinder-aur-versions:')"

printf 'aur-versions: %d check(s), %d failed\n' "$checks" "$failed"
[ "$failed" -eq 0 ]
