#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 tests/compat/state_compat.py "${FILEFINDER_BIN:-$PWD/target/debug/filefinder}" "$@"
