# Changelog

All notable changes to Arbol.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versions follow
[Semantic Versioning](https://semver.org/) - MAJOR: incompatible changes to the command line
or the `arbol-core` API, MINOR: new features, PATCH: fixes.

The release workflow uses the section of a version as the text of its GitHub Release.

## [Unreleased]

## [0.2.3] - 2026-12-09

### Added
- New looks for the desktop app, inspired by Windows 11's Fluent design: Fluent, Canopy,
  Compact, Contrast and Catppuccin (Latte in light mode, Mocha in dark), each in light
  and dark. Fluent is the new default; the original look stays available as Classic
  (View > Settings > Look). The new looks use the system font (Segoe UI on Windows),
  hide the Files and Folders columns in narrow windows, and show thousands separators.
- A theme gallery with light and dark screenshots of every look: `docs/themes.md`.

### Fixed
- The Name column now grows and shrinks with the window instead of keeping its first width.

## [0.2.2] - 2026-12-09

### Changed
- Microsoft Store version: hides *Restart as administrator* when its package doesn't
  declare `allowElevation` (the Store rarely approves it), so it no longer offers a
  button that can't work. The release workflow now builds the Store package without
  `allowElevation` unless the variable `STORE_ALLOW_ELEVATION` is `true`.

## [0.2.1] - 2026-12-08

### Fixed
- The desktop app did not open on Windows machines without an OpenGL 2 driver (virtual
  machines, Azure Virtual Desktop, remote desktop sessions). On Windows it now draws with
  Direct3D 12 (wgpu), which falls back to the built-in software driver, and tries OpenGL
  if that fails; elsewhere it tries OpenGL first, then wgpu. `ARBOL_RENDERER` (`wgpu`,
  `glow` or a list such as `wgpu,glow`) overrides the order.
- If the window still cannot be opened, or the app crashes, a message box now says why
  instead of the app closing silently.

## [0.2.0] - 2026-12-08

### Added
- Files inside folders: expanding a folder lists its files below the sub-folders, largest
  first, with size and share of the folder. Files can be opened, shown in the file manager,
  copied as a path or moved to the Recycle Bin like folders; the totals above are updated
  without a rescan. Works with the folder walk and the fast NTFS scan (a hard-linked file is
  listed once). Can be turned off (*View → Show files*) to save memory on very large drives
  (about 100 bytes per file); then each folder shows a `[N files]` row as before.
- `arbol-core`: `ScanOptions::keep_files` and `Node::file_list` (`FileEntry` with name, size
  and size on disk).
- Menu bar: *File* (Scan, Choose folder…, Exit), *View* (Size on disk, Show files, Expand all,
  Collapse all, Settings…) and *Help* (Arbol on GitHub, About Arbol).
- Settings window: show files, file size or size on disk, and a System / Light / Dark theme.
  Settings are remembered between runs.
- About window with version, project link and license.
- App icon, used for the window, the `.exe` files, the installer and the Store tiles
  (`assets/`). The Windows programs carry product name and version information.
- Windows installer `arbol-vX.Y.Z-windows-x64-setup.exe` (Inno Setup): per-user install
  without an admin prompt (all users optional), Start menu and optional desktop shortcut,
  uninstaller, English and German, silent install with
  `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`. Part of every GitHub Release from now on.
- Microsoft Store package: the release workflow builds an MSIX (`store-msix` workflow
  artifact) once the `STORE_*` repository variables are set; see `docs/releasing.md`. It
  declares `allowElevation` so *Restart as administrator* and the fast scan work; the
  variable `STORE_ALLOW_ELEVATION=false` removes it.
- Code signing for the Windows programs and the installer through SignPath Foundation,
  switched on by the `SIGNPATH_*` repository variables (inactive until the project is
  accepted).
- `CODE_SIGNING.md` with the code signing policy, team roles and privacy policy (Arbol sends
  no data anywhere), and `docs/releasing.md` for releases, SignPath and the Microsoft Store.
- `CHANGELOG.md`; the GitHub Release text now comes from it.

### Changed
- Folder names are shown in bold so folders and files are easy to tell apart.
- The README no longer compares Arbol with other tools.

## [0.1.0] - 2026-12-08

### Added
- `arbol-core`: parallel folder scan on all CPU cores that sums sizes and file counts per
  folder and ranks folders from largest to smallest; live progress counters and cancel.
  Symlinks and junctions are never followed, hard links count once (Unix), unreadable
  folders are flagged and the scan carries on.
- Fast NTFS scan on Windows: with administrator rights Arbol reads the volume's Master File
  Table directly instead of listing folders one by one, and falls back to the normal scan
  otherwise. Sparse and compressed files report their real size on disk; NTFS system files
  show up at the drive root. A file path is read as an NTFS disk image (any OS).
- Command line tool `arbol`: ranked tree (`--depth`, `--top`), the largest folders anywhere
  (`--flat`), `--on-disk`, `--walk` / `--mft`, `--one-file-system`, `--threads`.
- Desktop app `arbol-gui`: drive list, folder picker, scan with progress and Stop, sortable
  folder tree with size, share of the parent folder, file and folder counts; right-click to
  open, show in the file manager, copy the path, scan a sub-folder or move it to the Recycle
  Bin after a confirmation; *Restart as administrator* on Windows for the fast scan.
- GitHub Actions: CI on Windows, Linux and macOS; the release workflow builds Windows x64,
  Linux x64 and macOS (Apple Silicon and Intel) on a `v*` tag and publishes a GitHub Release
  with `SHA256SUMS.txt`.

[Unreleased]: https://github.com/tokitaari/arbol/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/tokitaari/arbol/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/tokitaari/arbol/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/tokitaari/arbol/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/tokitaari/arbol/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/tokitaari/arbol/releases/tag/v0.1.0
