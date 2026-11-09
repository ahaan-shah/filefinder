<p align="center">
  <img src="docs/images/icon.svg" width="72" height="72" alt="Filefinder">
</p>

<h1 align="center">Filefinder</h1>

<p align="center">
  <strong>A fast, keyboard-first file manager for Linux.</strong>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#views">Views</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#keyboard">Keyboard</a> ·
  <a href="https://github.com/ahaan-shah/filefinder/releases">Releases</a>
</p>

- **Four views.** List, columns, grid and two panes, with tabs and natural sorting.
- **Quick Look.** Space previews images, PDFs, text, media, archives and 3D model thumbnails.
- **File operations.** Copy, move, rename, trash, compress and extract, with undo. Rename many files at once.
- **Tags.** Seven tags in your theme's colours, set with `T` then `1` to `7`, found with `tag:red`.
- **Search.** Ranked results as you type.
- **Network and sharing.** SMB, SFTP, FTPS, WebDAV, NFS, Dropbox and Taildrop.
- **Devices.** USB and encrypted drives, phones and cameras, mounted from the sidebar.
- **Disk images.** Write an ISO or IMG to a USB drive, even compressed or zipped, and verify every byte.
- **Desktop integration.** Default file manager, “Show in folder” and Open/Save dialogs.
- **Your look.** Colours from your pywal palette, a choice of interface fonts, and Default, Vim, Mac or Windows keys.

## Install

```sh
gh api -H 'Accept: application/vnd.github.raw' repos/ahaan-shah/filefinder/contents/install.sh | sh
```

While the repository is private the installer goes through your [`gh`](https://cli.github.com) login.
Once it is public, this works too:

```sh
curl -fsSL https://raw.githubusercontent.com/ahaan-shah/filefinder/main/install.sh | sh
```

On Arch it installs the release's pacman package, which pulls in every dependency. On other
distributions it unpacks the same files under `/usr` and lists the runtime dependencies to install.
Either way it asks for `sudo`. Set `FILEFINDER_VERSION=0.1.0` to pin a version.

Make it your default file manager and file chooser with `filefinder --default` (undo with
`filefinder --default off`). To uninstall, append `-s -- --uninstall` to the `sh` at the end of the
install line; your settings are kept.

Filefinder themes itself from pywal: copy `packaging/wal/filefinder-colors.toml` to
`~/.config/wal/templates/` and rerun `wal`.

## Views

**List** for details, **grid** for photos and clips, **columns** for browsing with a preview, and
**two panes** (`Ctrl+4`) for two folders side by side. Filefinder can remember the view for each folder.

<p align="center">
  <img src="docs/images/grid.png" width="49%" alt="Grid view with image and video thumbnails">
  <img src="docs/images/list.png" width="49%" alt="Columns view with the preview column and file details">
</p>

**Space** opens Quick Look in any view. Page through a PDF, play media, zoom an image with `+` and
`-`, or look inside an archive, ISO image or package.

<p align="center">
  <img src="docs/images/pdf.png" alt="PDF preview with page navigation">
</p>

**Dragging** moves files within a device and copies them across devices. Hold Ctrl to copy, Shift to
move, or both to link. Drop files on Trash in the sidebar to trash them, and `z` brings them back.
Drag a file into a terminal to paste its path.

## Performance

Measured on 2 November 2026 with the 0.4.0 candidate at `8a7fd82f`, before the final
release cut. Tables show medians; [full observed ranges, versions and methodology](docs/bench/0.4.0-20261102.md)
are recorded with the data.

### 100,000 files

One folder of empty files on btrfs, three runs per app. Filefinder and Strata use List;
the other apps use their installed icon views.

| File manager | Version | First window | Settled | PSS | CPU |
| --- | --- | ---: | ---: | ---: | ---: |
| **Filefinder** | 0.4.0 | 319 ms | 0.75 s | 63.0 MiB | 0.53 s |
| Dolphin | 26.08.2 | 791 ms | 5.25 s | 235.1 MiB | 8.18 s |
| Nautilus | 51.1.0 | 931 ms | 20.33 s | 337.2 MiB | 21.67 s |
| Nemo | 6.6.4 | 928 ms | 22.61 s | 479.3 MiB | 26.03 s |
| PCManFM | 1.4.0 | 479 ms | 35.29 s | 124.4 MiB | 24.25 s |
| Strata | 1.1.1 | 835 ms | 1.80 s | 159.1 MiB | 1.83 s |
| Thunar | 4.20.10 | 601 ms | 19.71 s | 394.9 MiB | 19.82 s |

Filefinder's samples are fresh; unchanged rival measurements were reused after matching the
machine, session, versions and fixture. First window means compositor registration;
settled means 500 ms of process-tree CPU quiet. Neither measures paint or input readiness.

### Search across one million files

Thirty measured runs per engine, plus two five-round noise batches.

| Search engine | Version | First result | Backend PSS after indexing |
| --- | --- | ---: | ---: |
| **Filefinder** | 0.4.0 | 166 ms | 75.7 MiB |
| nd | 0.2.1 | 1617 ms | 145.6 MiB |
| fff | 0.11.1 | 3172 ms | 221.2 MiB |
| FSearch | 0.3.0 | 4938 ms | 157.0 MiB |

The clock runs from backend `searchopen` to the first nonempty current-generation IPC rows.
Process creation and initial listing are outside it. These are backend measurements, not
GUI-open timings. Filefinder's mixed typed-first quality still trails nd and fff;
[the results include those losses](docs/bench/0.4.0-20261102.md#method-and-scope).

### Compared with 0.3.12

Three interleaved cold runs per build on the same minipc.

| Metric | 0.4.0 | 0.3.12 |
|---|---:|---:|
| First window | 348 ms | 525 ms |
| GUI + backend PSS | 58.6 MiB | 88.4 MiB |
| Resident GPU memory | 83.4 MiB | 142.7 MiB |

The baseline is a frozen copy of the 0.3.12 package. PSS and GPU memory are sampled
three seconds after mapping.

### Media

The 2,000-entry fixture contains 1,800 thumbnailable media files and 200 text controls.
Filefinder's first-window, settled and CPU values have three valid samples. Memory has only
two, and its observed use is higher than Thunar's and Nemo's. Incomplete measurements
for the other apps prevent a complete media ranking. [Recorded values and gaps](docs/bench/0.4.0-20261102.md#media).

[Data and provenance](docs/bench/0.4.0-20261102.md) · [Method](docs/benchmarks.md) ·
[Historical results](docs/bench/local-0.3.10-20261012.manifest.md)

## Keyboard

Press **?** for the full keymap, or **,** to change settings.

| Action | Keys |
|---|---|
| Move / parent / enter | `j` `k` / `h` / `l` |
| Open with the default app | `Enter` |
| Quick Look | `Space` |
| Select / extend selection | `v` / `Shift` + arrows |
| Copy / cut / paste | `y` `x` `p`, or `Ctrl+C` `Ctrl+X` `Ctrl+V` |
| Rename / trash / undo / redo | `r` or `F2` / `dd` or `Delete` / `z` / `Ctrl+Shift+Z` |
| Tag the selection | `T`, then `1` to `7` |
| New folder | `Ctrl+Shift+N` |
| Search / filter the list | `f` / `/` |
| Enter a path, or jump to a folder by name | `:` or `Ctrl+L`, then a path or a name |
| List / columns / grid / two panes | `Ctrl+1` / `Ctrl+2` / `Ctrl+3` / `Ctrl+4` |
| Next / previous area | `Tab` / `Shift+Tab` |
| New tab / close tab / switch tab | `t` / `w` / `1` to `9` |
| Open terminal / context menu | `Ctrl+T` / `m` |
| Show hidden files | `.` |
| Zoom an image in Quick Look / fit | `+` `-` / `0` |

The Windows preset uses `Ctrl+Shift+1/2/3/4` for views and `Ctrl+Y` for redo.
See [the full key table](keys.toml) for preset bindings and pointer actions.

## Build

Requires Rust and the runtime dependencies in `packaging/local/PKGBUILD`.

```bash
cargo build --locked --release --workspace
./target/release/filefinder --gui
```

Pass a directory to open it, or `--select <path>` to reveal a file. `cd packaging/local && makepkg -si`
builds and installs a pacman package from the checkout, and `scripts/package-linux.sh` builds the
release assets.

See [PLUGINS.md](PLUGINS.md) to write, validate, install and debug a Filefinder plugin.

## Licence

[MIT](LICENSE). Filefinder is a fork of [Flea](https://github.com/thisisgm/flea) by thisisgm.

The language marks in `ui/js/LangMarkPaths.js` use [simple-icons](https://github.com/simple-icons/simple-icons)
geometry (CC0 1.0) and remain their owners' trademarks.
