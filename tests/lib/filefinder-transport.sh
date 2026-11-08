#!/bin/bash
# Shell entry points share the owned-window implementation with Python harnesses.
filefinder_test_helper=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/filefinder_transport_cli.py

filefinder_test_launch() {
    local path=$1 log=$2
    shift 2
    export FILEFINDER_TEST_OWNER_PID=$$
    FILEFINDER_TEST_WINDOW=$(python3 -B "$filefinder_test_helper" start "$path" --log "$log" "$@") || return $?
    export FILEFINDER_TEST_WINDOW
    FILEFINDER_TEST_PID=$(python3 -B "$filefinder_test_helper" pid "$FILEFINDER_TEST_WINDOW") || return $?
}

filefinder_test_call() { python3 -B "$filefinder_test_helper" call "$FILEFINDER_TEST_WINDOW" "$@"; }
filefinder_test_quit() { python3 -B "$filefinder_test_helper" quit "$FILEFINDER_TEST_WINDOW"; }
filefinder_test_stop() { python3 -B "$filefinder_test_helper" stop "$FILEFINDER_TEST_WINDOW"; }
filefinder_test_stop_all() { python3 -B "$filefinder_test_helper" stop-all "$FILEFINDER_TEST_WINDOWS_ROOT"; }

filefinder_test_exec() {
    export FILEFINDER_TEST_OWNER_PID=$$
    python3 -B "$filefinder_test_helper" exec -- "$@"
}

filefinder_test_running() {
    local pattern=$1 found=0 line
    while IFS= read -r line; do
        [ "$line" = "$pattern" ] || continue
        found=1
    done < <(ps -eo args=)
    if [ "$found" = 1 ]; then
        ps -eo pid=,args= | while read -r pid rest; do
            [ "$rest" = "$pattern" ] && printf '%s\n' "$pid"
        done
        return 0
    fi
    return 1
}
