#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 tests/compat/legacy_upgrade.py "${FILEFINDER_BIN:-$PWD/target/debug/filefinder}" --helpers
