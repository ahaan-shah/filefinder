# filefinder

A keyboard-first GUI file manager for Linux (Rust + GPUI), Ahaan's own app. It started from the
MIT-licensed Flea by GM as a scaffold; it is now standalone and owes nothing to Omarchy or Flea at
runtime. LocalSend and Taildrop ship built in as plugins.

## Layout

- `src/` — core crate and the `filefinder` binary: backend (file ops, mounts, previews), CLI,
  i18n, the `ui_logic_*` modules that hold pure view logic, and the TUI.
- `crates/filefinder-gui/` — the GPUI front end (`window/`, `list/`, `g2/` boards and cards).
- `i18n/<lang>/filefinder.json` — catalogs; `en` is the source. Language comes from
  `~/.config/filefinder/language`, else `$LANG`.
- `figures/` — JS figure workers for Markdown maths/diagrams, installed to `/usr/share/filefinder/figures`.
- `packaging/` — desktop file, icon, D-Bus service, pacman hook, `local/PKGBUILD`.
- GPUI comes from the fork `github.com/ahaan-shah/gpui` (pinned rev in `Cargo.toml`).

## Environment

- Arch, Hyprland with a **Lua** config (`~/.config/hypr/hyprland.lua`), not Omarchy.
- Colours from pywal (`packaging/wal/filefinder-colors.toml` template).
- `wtype` cannot test Super binds (they arrive as Super+Esc).

## Working agreements

- Don't rebuild or relaunch unless asked. Commit only when asked.
- Screenshot the real window, never a nested Hyprland:
  `grim -g "$(hyprctl clients -j | jq -r '.[]|select(.class=="filefinder")|"\(.at[0]),\(.at[1]) \(.size[0])x\(.size[1])"')" out.png`
- Close the app with `hyprctl dispatch "hl.dsp.window.close({window='class:filefinder'})"`, not a
  `pkill -f` that can match your own shell.

## Build / run

```bash
cargo check --workspace --all-targets          # CI runs this with --locked
cargo build --profile fast --workspace         # -> target/fast/
setsid nohup ./target/fast/filefinder --gui ~ &
```

Run `filefinder --gui`, not `filefinder-gui` directly (that fails with "Settings could not be read").
The workspace is large: checks take minutes, full test runs much longer.

## Release

Bump versions (`Cargo.toml`s, `packaging/local/PKGBUILD`), add a `CHANGELOG.md` entry, then
`git tag vX.Y.Z && git push origin vX.Y.Z`. `.github/workflows/release.yml` builds the pacman package
and tarball in an Arch container and publishes them with `SHA256SUMS` and `install.sh`.

Install: the curl line in the README; until the repo is public, use
`gh api -H 'Accept: application/vnd.github.raw' repos/ahaan-shah/filefinder/contents/install.sh | sh`.
After a dependency change run `tools/filefinder-third-party-licenses` (CI-free; `--check` verifies).
