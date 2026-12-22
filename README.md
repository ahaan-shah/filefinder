<p align="center">
  <img src="docs/images/icon.svg" width="72" height="72" alt="filefinder">
</p>

<h1 align="center">filefinder</h1>

<p align="center">
  <strong>A fast, keyboard-first file manager for Linux.</strong>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#views">Views</a> ·
  <a href="#keyboard">Keyboard</a> ·
  <a href="#build">Build</a> ·
  <a href="https://github.com/ahaan-shah/filefinder/releases">Releases</a>
</p>

- **Four views.** List, columns, grid and two panes, with tabs, natural sorting and a preview beside any of them.
- **Quick Look.** Space previews images, PDFs, text, Markdown (with maths and diagrams), media, archives and 3D models.
- **File operations.** Copy, move, rename, trash, compress and extract, with undo. Rename many files at once.
- **Tags.** Seven colour tags, set with `T` then `1` to `7`, found with `tag:red`.
- **Search.** Ranked results as you type from the open folder and everything inside it, and file contents with `Ctrl+G`.
- **Network.** SMB, SFTP, FTPS, WebDAV, NFS and rclone remotes.
- **Sharing.** Send files to nearby devices with LocalSend, or to your own with Taildrop, from the right-click menu.
- **Devices.** USB and encrypted drives, phones and cameras, mounted from the sidebar.
- **Disk images.** Write an ISO or IMG to a USB drive, even compressed or zipped, and verify every byte.
- **Desktop integration.** Default file manager, "Show in folder" and Open/Save dialogs.
- **Your look.** Colours from your pywal palette, a choice of interface fonts, Nerd Font file icons, and Default, Vim, Mac or Windows keys.

## Install

```sh
gh api -H 'Accept: application/vnd.github.raw' repos/ahaan-shah/filefinder/contents/install.sh | sh
```

While the repository is private the installer goes through your [`gh`](https://cli.github.com) login.
Once it is public, this works too:

```sh
curl -fsSL https://raw.githubusercontent.com/ahaan-shah/filefinder/main/install.sh | sh
```

After that Filefinder updates itself: it installs each new release in the background and shows a
Restart pill when one is ready. `FILEFINDER_NO_UPDATE=1` turns that off.

On Arch it installs the release's pacman package, which pulls in every dependency. On other
distributions it unpacks the same files under `/usr` and lists the runtime dependencies to install.
Either way it asks for `sudo`. Set `FILEFINDER_VERSION=0.1.0` to pin a version.

Make it your default file manager and file chooser with `filefinder --default` and
`filefinder --picker` (undo each with `off`). To uninstall, append `-s -- --uninstall` to the `sh`
at the end of the install line; your settings are kept.

filefinder themes itself from pywal: copy `packaging/wal/filefinder-colors.toml` to
`~/.config/wal/templates/` and rerun `wal`. It follows `$LANG` for its language, or the first line
of `~/.config/filefinder/language` (for example `de`).

## Views

**List** for details, **grid** for photos and clips, **columns** for browsing with a preview, and
**two panes** for two folders side by side. filefinder can remember the view for each folder.

**Space** opens Quick Look in any view. Page through a PDF, play media, zoom an image with `+` and
`-`, or look inside an archive, ISO image or package.

**Dragging** moves files within a device and copies them across devices. Hold Ctrl to copy, Shift to
move, or both to link. Drop files on Trash in the sidebar to trash them, and `u` brings them back.
Drag a file into a terminal to paste its path.

## Keyboard

Press **?** for the full keymap, or **,** to change settings.

| Action | Keys |
|---|---|
| Sidebar / files / preview | `Ctrl+←` / `Ctrl+→` |
| Move / parent / enter | `j` `k` / `h` / `l`, or `Alt+↑` / `Alt+↓` |
| Back / forward | `Alt+←` / `Alt+→` |
| Open with the default app | `Enter`, or `Ctrl+O` |
| Quick Look / properties | `Space` / `I`, `Ctrl+I` or `Alt+Enter` |
| Select / extend selection / invert | `v` / `Shift` + arrows / `Ctrl+Shift+I` |
| Copy / cut / paste | `y` `x` `p`, or `Ctrl+C` `Ctrl+X` `Ctrl+V` |
| Rename / trash / delete for good | `r` or `F2` / `d` or `Delete` / `D` |
| Undo / redo | `u` or `z` / `U` or `Ctrl+Shift+Z` |
| Tag the selection | `T`, then `1` to `7` |
| New folder / new file | `n` or `Ctrl+Shift+N` / `a` |
| New tab / open in a new tab / new window | `Ctrl+T` / `O` / `Ctrl+N` |
| Open or close a folder in place | `Ctrl+Shift+→` / `Ctrl+Shift+←` |
| Search here and below / filter the list | `/` / `f` |
| Home folder / close the window | `~` / `q` |
| Enter a path, or jump to a folder by name | `:` or `Ctrl+L`, then a path or a name |
| List / grid / columns | `Ctrl+1` / `Ctrl+2` / `Ctrl+3` |
| Show hidden files / toggle the sidebar | `Ctrl+H` or `.` / `F9` |
| Open terminal / context menu | `Ctrl+Shift+T` / `m` |
| Zoom an image in Quick Look / fit | `+` `-` / `0` |

See [the full key table](keys.toml) for every preset's bindings and pointer actions.

## Build

Requires Rust and the runtime dependencies in `packaging/local/PKGBUILD`.

```bash
cargo build --locked --release --workspace
./target/release/filefinder --gui
```

Pass a directory to open it, or `--select <path>` to reveal a file. `cd packaging/local && makepkg -si`
builds and installs a pacman package from the checkout. A `v*` tag builds and publishes a release
through `.github/workflows/release.yml`.

See [PLUGINS.md](PLUGINS.md) to write, validate, install and debug a filefinder plugin.

## Credits

filefinder started from the code of [Flea](https://github.com/thisisgm/flea) by GM (MIT). Its
backend, views, previews and file operations are Flea's proven engine; the look, the defaults and
the integrations are filefinder's own. Thank you, GM.

filefinder also stands on [GPUI](https://github.com/zed-industries/zed) from Zed (Apache-2.0),
through [its own fork](https://github.com/ahaan-shah/gpui), the bundled interface fonts (OFL), and
[Lucide](https://lucide.dev) icons (ISC). The language marks use
[simple-icons](https://github.com/simple-icons/simple-icons) geometry (CC0 1.0) and remain their
owners' trademarks.

## Licence

[MIT](LICENSE).
