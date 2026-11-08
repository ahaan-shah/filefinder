#!/bin/bash
# Native acceptance for the archive and flash cards: the ui.sh cases and visual scenes in both arms, inside a marked sandbox.
set -euo pipefail
: "${W:?absolute staged candidate tree}" "${Q_BIN:?verified v0.3.12 launcher}" "${G_BIN:?verified GPUI filefinder binary}"
[[ $W == /* && -d $W ]] || { printf 'W must be an absolute tree\n' >&2; exit 2; }
[[ $Q_BIN == /* && -x $Q_BIN && $G_BIN == /* && -x $G_BIN ]] || { printf 'Q_BIN and G_BIN must be absolute executables\n' >&2; exit 2; }
cd "$W"
mkdir -p "$W/.superpowers/g2-op2"
E=$(mktemp -d "$W/.superpowers/g2-op2/native.XXXXXXXX")
: > "$E/.filefinder-test-sandbox"
cases=(operations "ui:cap_flasher" "ui:cap_archives_format_live" "ui:cap_iso")
runtime=${XDG_RUNTIME_DIR:?native compositor runtime}
for arm in qml gpui; do
    mkdir -p -m 700 "$E/$arm"/{config,state,cache,runtime,home}
    if [ -d "$runtime/hypr" ]; then ln -s "$runtime/hypr" "$E/$arm/runtime/hypr"; fi
    if [[ ${WAYLAND_DISPLAY:-} != /* && -S "$runtime/${WAYLAND_DISPLAY:-}" ]]; then
        ln -s "$runtime/$WAYLAND_DISPLAY" "$E/$arm/runtime/$WAYLAND_DISPLAY"
    fi
    if [ -S "$runtime/.ydotool_socket" ]; then ln -s "$runtime/.ydotool_socket" "$E/$arm/runtime/.ydotool_socket"; fi
    bin=$Q_BIN
    [ "$arm" != gpui ] || bin=$G_BIN
    env WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-}" FILEFINDER_FRONTEND="$arm" FILEFINDER_BIN="$bin" HOME="$E/$arm/home" \
        XDG_CONFIG_HOME="$E/$arm/config" XDG_STATE_HOME="$E/$arm/state" XDG_CACHE_HOME="$E/$arm/cache" \
        XDG_RUNTIME_DIR="$E/$arm/runtime" bash tests/ui.sh "${cases[@]}" > "$E/$arm/ui.log" 2>&1 || printf '%s ui.sh exit %s\n' "$arm" "$?" >> "$E/failures"
done
test -x tools/filefinder-ci-visual || { printf 'BLOCKED: the GPUI scene CLI tools/filefinder-ci-visual is absent\n' >&2; exit 2; }
[ -n "${FILEFINDER_VISUAL_DESIGN:-}" ] || { printf 'BLOCKED: FILEFINDER_VISUAL_DESIGN unset\n' >&2; exit 2; }
for arm in qml gpui; do
    tools/filefinder-ci-visual --frontend "$arm" --manifest tests/visual/g2/op2.json --output "$E/visual/$arm" --design "$FILEFINDER_VISUAL_DESIGN" \
        || printf '%s filefinder-ci-visual exited %s\n' "$arm" "$?" >> "$E/failures"
done
printf 'evidence %s\n' "$E"
[ ! -s "$E/failures" ]
