#!/bin/bash
# Controller-only network acceptance; the shared harness owns the isolated window and fixtures.
set -euo pipefail
pl2_repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd -P)
: "${FILEFINDER_BIN:?set the exact staged candidate or frozen oracle binary}"
source "$pl2_repo/tools/filefinder-ipc"
filefinder_ipc_init "$FILEFINDER_BIN" "${FILEFINDER_FRONTEND:-gpui}"
export FILEFINDER_FRONTEND=${FILEFINDER_FRONTEND:-gpui}
if [ "$#" -eq 0 ]; then
    set -- network netmark networkauth networktimeout gvfs_cleanup gvfs sharebrowser hangshare hanglisting hanginspect
fi
exec /bin/bash "$pl2_repo/tests/ui.sh" "$@"
