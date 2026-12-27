# Changelog

All notable changes to filefinder are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [0.4.3] - 2026-12-27

First public release.

### Changed
- The installer and the background updater download straight from the public
  releases; neither uses the GitHub CLI or a token any more.

### Fixed
- `curl … | sh` lets pacman ask its questions in the terminal, instead of
  reading them from the script.

## [0.4.2] - 2026-12-27

### Changed
- Settings, the key sheet, menus and every popup card fade in and fade out again,
  their backdrop with them, instead of appearing at once.
- Highlights glide between rows with a soft start and stop, and fade in and out
  where they appear and leave: files, sidebar, menus, tabs, address suggestions
  and the Settings section list.
- Switches slide, choice pills and hovers fade, and each Settings page eases in.
- Settings rows no longer light up under the pointer; only the section list shows
  where you are.

## [0.4.1] - 2026-12-27

### Changed
- One highlight in the window: moving to the sidebar takes it along, and a small
  bar marks the open place while you are in the files.
- The right-click menu opens at once and fills in the slower entries, with a
  rounded accent highlight.
- Tabs are rounded and the open one is filled with the highlight colour.
  `Ctrl+Tab` and `Ctrl+Shift+Tab` walk through them; `Ctrl+→` reaches the preview.
- The search and filter strips are rounded like the card they sit in.
- Plugin pages have a back button at the top, ticks beside what a plugin may
  access, and the same rounded highlight as the rest of the app.

### Fixed
- Clicking anywhere on a settings row such as Thumbnail size changes it, not only
  its arrow.
- The licences of the bundled fonts and icons ship with the package.

## [0.4.0] - 2026-12-22

### Changed
- A new, softer look: rounded cards on a quiet ground, gentler lines and
  colours from your palette, words in sentence case, more room around text, and
  motion that glides instead of jumping.
- Settings is a small floating box instead of filling the window.
- Simpler one-press keys: `d` trashes, `D` deletes for good, `u` undoes, `U`
  redoes, `n` makes a folder, `a` a file, `/` searches, `f` filters, `~` goes
  home, `O` opens a tab and `q` closes the window. Vim, Mac and Windows keys are
  still in Settings.
- `Ctrl+←` and `Ctrl+→` move between the sidebar, the files and the preview.
  Opening a folder in place moved to `Ctrl+Shift+→` and `Ctrl+Shift+←`.
- Folder sizes appear almost at once. Folders are measured side by side, and one
  you have seen before shows its last size while it is checked again.
- Search covers the open folder and everything inside it.

### Added
- The preview sits on the right in every view, not only in columns.
- LocalSend works without installing anything else. Files go over an encrypted
  connection held to the device you picked, and devices with encryption turned
  off are never offered.
- Taildrop, for sending files to your own devices over Tailscale.

### Fixed
- Holding a key down no longer trashes, pastes, undoes or opens things over and
  over; one press does it once.
- The message after a file operation says when items were skipped, whatever your
  undo key is.
- Smooth highlight and rounded corners on previews, rows and menus.
- Searching the keyboard shortcuts finds a key typed the way it is shown.
- A new window uses about a quarter less memory than before.

## [0.3.1] - 2026-11-22

### Fixed
- Every open Filefinder window shows the Restart pill within five minutes of an
  update being installed, whether another window or `pacman -Syu` installed
  it, instead of waiting for its next six-hourly check.

## [0.3.0] - 2026-11-22

### Added
- Filefinder keeps itself up to date. A few minutes after launch, and every
  six hours after that, it checks for a new release and installs it in the
  background, with no password and nothing to click. When it is done, a small
  "Filefinder 0.x.y is installed · Restart" pill appears above the footer;
  click it (or run `filefinder --action restartForUpdate`) to reopen in the
  same folder on the new version. Set `FILEFINDER_NO_UPDATE=1` to turn this off.
  It uses your `gh` login while the repository is private.

### Changed
- Search starts in the folder you have open; Tab widens it to your Home folder.

### Fixed
- Filefinder no longer grows to half a gigabyte or more after a day of
  previewing pictures. It now uses about 300 MB and gives memory back when idle.
- Previewing 3D models, or pictures that fail to load, no longer keeps their
  images in memory after you move on.

## [0.2.0] - 2026-11-16

### Added
- Drag folders onto the sidebar to add them to your places: drop them on an
  empty part of the sidebar, a heading, or the top or bottom edge of a
  favourite to place them there. The middle of a favourite still moves files
  into it.
- A "Search settings" field always sits at the top of the Settings sidebar.

### Changed
- Settings looks like Spotsie: each section is a rounded card with its title
  inside, rows have no leading icons, the header has a large title and a
  round close button, and Plugins uses toggle switches like the other pages.
- The toolbar's settings button is a gear.
- Every selected row, the one under the cursor included, uses the same
  accent highlight, so a Ctrl or Shift selection reads as one even band.
- Programs Filefinder launches no longer inherit its Vulkan driver filter,
  so they can use a sleeping discrete GPU.

## [0.1.0] - 2026-11-09

The first release: [Flea](https://github.com/thisisgm/flea) 0.4.0 without
Omarchy, themed from pywal and restyled to sit beside Spotsie and Magpie.


### Added
- Colours from your pywal palette (`packaging/wal/filefinder-colors.toml`).
- Nerd Font file icons in the list, columns and grid views, with Material
  folders for Desktop, Documents, Downloads, Music, Pictures and Videos.
- A choice of interface fonts in Settings › Display.
- A custom sidebar: hide places, add named sections, and move favourites
  between them.
- Nautilus keys: Ctrl+H hidden files, Ctrl+T new tab, Ctrl+1/2/3 views,
  Alt+arrows, Ctrl+I properties, F9 sidebar.
- A "New Window" action on the app-menu entry.
- A one-line installer for Linux.

### Changed
- Rounded, inset rows and a 12px window margin, with room between the
  highlight and the column header.
- The logo is the folder the file list draws.
- The window closes on the first close request; work in flight finishes in
  the background.

### Removed
- Omarchy integration, the update checker and links to GitHub
  sponsors and issues.
