# Changelog

All notable changes to filefinder are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-11-09

The first release: [Flea](https://github.com/thisisgm/flea) 0.4.0 without
Omarchy, themed from pywal and restyled to sit beside Spotsie and Magpie.
Flea's own history is in [docs/flea-changelog.md](docs/flea-changelog.md).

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
