# Changelog

All notable changes to filefinder are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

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
