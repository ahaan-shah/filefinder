#!/usr/bin/env bash
# Declarations name overrides, not successful cases or native acceptance.
declare -a filefinder_uish_modules=()
declare -A filefinder_uish_assignments=()
filefinder_uish_module() {
    local module=$1
    shift
    filefinder_uish_modules+=("$module")
    filefinder_uish_assignments["$module"]="$*"
}
filefinder_uish_module tests/ui-uish/common-observers.sh scroll colour lifted settings
filefinder_uish_module tests/ui-uish/launch.sh select renderer
filefinder_uish_module tests/ui-uish/state.sh xwsettings xwwatch makedefault
filefinder_uish_module tests/ui-uish/sizes.sh dirsortstale nosweep hiddenlast
filefinder_uish_module tests/ui-uish/inline-rename.sh clickedge renamefirst renamelife renamefar
filefinder_uish_module tests/ui-uish/modal-routing.sh collide menu clickthrough wheelunder
filefinder_uish_module tests/ui-uish/places.sh editplace placemenu rename recent
filefinder_uish_module tests/ui-uish/network-form.sh network netmark networkauth
filefinder_uish_module tests/ui-uish/network-service.sh networktimeout gvfs unmount hangshare hanglisting
filefinder_uish_module tests/ui-uish/devices.sh unmounted optical phones eject poweroff
filefinder_uish_module tests/ui-uish/providers.sh sharebrowser taildrop providers
filefinder_uish_module tests/ui-uish/thumbnails.sh thumbs hashcache stale userthumbnailer
filefinder_uish_module tests/ui-uish/quick-look.sh open preview lookopen relstart
filefinder_uish_module tests/ui-uish/documents.sh pdffocus columns views formats
filefinder_uish_module tests/ui-uish/media.sh mute previewviews
filefinder_uish_module tests/ui-uish/preview-swap.sh watch previewswap
filefinder_uish_module tests/ui-uish/tabs.sh tabs tabdrag middleclick opentab folderviews
filefinder_uish_module tests/ui-uish/operations.sh dd ddclick operations transferlive xwundo
filefinder_uish_module tests/ui-uish/open-with.sh openterminal makeexec openwithdesign
filefinder_uish_module tests/ui-uish/drag.sh griddrop railpointer dualautohidereveal dualdivider
filefinder_uish_module tests/ui-uish/menus.sh querypaste runscript background hidden reload focus columnsbackground
filefinder_uish_module tests/ui-uish/backend.sh terminal

filefinder_uish_module tests/ui-uish/autofit.sh columnautofit
filefinder_uish_module tests/ui-uish/input.sh shiftscroll overlays

filefinder_uish_load() {
    [[ "$test_frontend" == gpui ]] || return 0
    python3 -B "$repo/tests/lib/filefinder_uish_inventory.py" --repo "$repo" --check >/dev/null || return 1
    local module name
    for module in "${filefinder_uish_modules[@]}"; do
        if [[ ! -f "$repo/$module" ]]; then
            [[ "$module" == tests/ui-uish/common-observers.sh ]] && continue
            printf 'missing GPUI override module: %s\n' "$module" >&2
            return 1
        fi
        . "$repo/$module" || return 1
        for name in ${filefinder_uish_assignments[$module]}; do
            declare -F "case_$name" >/dev/null || return 1
        done
    done
}
