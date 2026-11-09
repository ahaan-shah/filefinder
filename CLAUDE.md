# filefinder — handoff notes

filefinder is Ahaan's personal fork of [thisisgm/flea](https://github.com/thisisgm/flea), a fast
keyboard-first GUI file manager (Rust + GPUI). The goal is the same app with **Omarchy and
Flea-specific external features stripped out**, themed from Ahaan's system palette, and restyled to
match Ahaan's own apps **Spotsie** (`~/projects/spotsie`) and **Magpie** (`~/projects/magpie`).

`AGENTS.md` is upstream's (renamed) architecture guide: read it before deep changes, but note it
still describes Omarchy and the old QML front end in places.

## Environment

- Arch Linux, Hyprland (scale 2x, Intel Iris Xe; Vulkan works), **not Omarchy**.
- Theme comes from **pywal** (gruvbox-material dark). Ahaan's other apps use yazi, kitty, Nautilus.
- JetBrainsMono Nerd Font is installed (used for file icons). No Inter installed system-wide (bundled instead).

## Working agreements

- Ahaan sends features in batches. **Don't rebuild or relaunch unless asked**; when asked, build and
  relaunch (close the running instance first, without `pkill -f` matching your own shell).
- Commit only when asked. Work is on branch **`filefinder`** (off upstream `main`).
- **Do not** try a private headless Hyprland for screenshots: it grabbed the real DRM connectors and
  aborted. To check visuals, screenshot the real window:
  `grim -g "$(hyprctl clients -j | jq -r '.[]|select(.class=="com.thisisgm.filefinder")|"\(.at[0]),\(.at[1]) \(.size[0])x\(.size[1])"')" out.png`

## Build / run / install

```bash
cargo check --workspace            # fast type-check (also: --tests)
cargo build --profile fast --workspace   # quick optimised build -> target/fast/
./target/fast/filefinder --gui ~         # launch a test build (detach with setsid nohup … &)
cd packaging/local && makepkg -f --nodeps   # full release pacman package, ~12 min
sudo pacman -U packaging/local/filefinder-0.4.0-1-x86_64.pkg.tar.zst   # needs Ahaan's password
```

- `fast` profile (thin LTO, incremental) was added to `Cargo.toml` for iteration.
- `packaging/local/PKGBUILD` builds from this tree with no `omarchy` dependency. The Makefile no
  longer symlinks `/usr/share/omarchy/shell`.
- Keybindings live in `keys.toml`; after editing, regenerate:
  `./tools/filefinder-keymap-gen <scratch>.js --rust src/keys_generated.rs --catalog i18n/en/filefinder.json`
- The English catalog `i18n/en/filefinder.json` is compiled in; add new UI strings there.

## What has been done (all in commit `d5f2c6bb1`)

**Rename.** Every `flea`/`Flea`/`FLEA` became `filefinder`/`Filefinder`/`FILEFINDER` across code,
paths, file names, app id (`com.thisisgm.filefinder`), env vars and text. `startup-order.txt` holds
mangled symbols with fixed length prefixes (`14filefinder_gui`, `10filefinder`).

**Palette.** All colour loaders go through `filefinder::theme::colors_file()` (`src/theme/source.rs`):
`$FILEFINDER_COLORS` or `~/.cache/wal/filefinder-colors.toml`, rendered by the pywal template
`~/.config/wal/templates/filefinder-colors.toml` (source: `packaging/wal/`). Orange (for tags) is
derived from red+yellow when the palette lacks it (`src/theme/tokens.rs`, `src/ui_logic_pl4/tagtheme.rs`).

**Removed.** Update checker (`src/update.rs` deleted, GUI polling stubbed in
`window/settings/update.rs`), GitHub issue/sponsor links, Omarchy language row, Hyprland-icons and
Scale settings, all Settings hint/caption subtext (filtered centrally in `src/ui_logic_st1/pages.rs`).

**Fonts.** Magpie's OFL fonts bundled in `crates/filefinder-gui/assets/fonts`, registered in
`presentation/ui_fonts.rs`; choice stored as `display.font` (list in `src/ui_logic_st1/fonts.rs`,
schema `FONT_VALUES` in `src/uischema.rs`). Settings › Display › Interface font is a radio sub-page
(`Row.radio`). Default base size 14.

**Restyle (Spotsie/Magpie tokens).** Window inset 12px (`state_layout.rs` `WINDOW_INSET`,
`Geometry::offset`). Rounded inset row plates in list (`list/element.rs` `ROW_INSET`/`ROW_RADIUS`),
columns, grid and sidebar (`rail/paint.rs`). Settings: wider card, roomier rows/groups
(`g2/st1/geometry.rs` `ROW_AIR`), pill choice chips, toggle switches (`g2/st1/marks.rs` `check`),
rounded nav. Round hover discs on toolbar buttons (`path/chrome/button.rs`).

**Icons.** `crates/filefinder-gui/src/list/nerd.rs`: yazi-style Nerd Font glyphs tinted from the
palette — Material folder family (`md-folder` + emblem variants for Desktop/Documents/Downloads/
Music/Pictures/Videos/…), per-extension file glyphs. Used in list, columns and grid views; falls
back to the old SVG marks if no Nerd Font is installed. The sidebar still uses the old outline icons.

**Logo.** Folder + magnifying glass. Colour: `packaging/com.thisisgm.filefinder.svg` (also
`docs/images/icon.svg`); monochrome: `g2/st1/glyphs.rs` "filefinder" and `g2/fb1/mark.rs` `LOGO`
(empty-folder hero).

**Loading.** The Omi mark was replaced by a dot-ring spinner (`feedback/spinner.rs` `paint_dots`).

**Scrolling.** Rubber-band overscroll is off (`input/scroll.rs` `RUBBER_BAND = false`).

**Keys.** Nautilus chords added to the default preset in `keys.toml`: Ctrl+H hidden, Ctrl+T new tab
(terminal moved to Ctrl+Shift+T), Ctrl+1/2/3 = list/grid/columns, Alt+←/→/↑/↓, Ctrl+I and
Alt+Enter properties, Ctrl+Shift+I invert, Ctrl+O open, F9 sidebar. Old Flea keys kept otherwise.
Not done: Ctrl+D bookmark (still pageDown; no bookmark action exists).

**Custom sidebar.** Stored in ui.json: `places.hiddenPlaces` (paths), `places.sections` (names, in
order), and an optional `section` on each `places.favourites[]` record. Logic:
`src/ui_logic_pl4/sections.rs` (`customize()` applied in `g2/pl4/producer_sources.rs`). Right-click
menu rows (`ff*` actions) in `g2/mn1/place_host.rs`, handled in `window/settings/sections.rs`
(names asked via the plugin input card). Settings › Places has Sidebar Places toggles and a
Sections group (`src/ui_logic_st1/pages_places.rs`, `edit.rs`, `window/settings/actions.rs`).
Both schema keys use `Rule::Texts` — `Rule::Ids` rejected paths/spaces (that was the "doesn't work"
bug). Empty sections don't draw in the sidebar.

## State at handoff

- A release package is built at `packaging/local/filefinder-0.4.0-1-x86_64.pkg.tar.zst`; Ahaan
  still needs to run the `sudo pacman -U` above. A test build (`target/fast/filefinder-gui`) may be
  running; after install, close it and launch `/usr/bin/filefinder --gui`.
- Uncommitted at time of writing: only this `CLAUDE.md`.
- Nothing has been verified visually beyond the main list view; Settings pages, menus, sections,
  spinner and grid icons were only type-checked. Expect polish feedback.
- Many upstream tests assume Omarchy, the old strings or the removed updater; they compile but a
  full test run will fail in places. New unit tests: `sections::tests`, `fonts::tests`.

## Likely next requests / known gaps

- Sidebar icons still outline SVGs; search field, context menus, column headers, status bar,
  quick-look cards not yet restyled.
- Section headings in the sidebar have no right-click of their own (rename/delete via a row in the
  section or Settings).
- Remaining Omarchy coupling: shell.toml font/transparency inputs, glass toggles, the shelf plugin
  (`shelf/`, writes `~/.config/omarchy/plugins/...`), `omarchy:` i18n references (fall back to English).
