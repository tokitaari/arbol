# arbol

Directory tree with the total size of folders: scan a drive quickly and rank
its folders from largest to smallest.

Windows first; Linux and macOS work too.

> Status: early. Desktop app, command line tool, and a fast NTFS scan on
> Windows.

![Arbol desktop app](docs/screenshot.png)

## Desktop app

Run `arbol-gui` (or `arbol-gui.exe`), pick a drive or folder and press
**Scan**. Folders are listed largest first, followed by the files in each
folder. Click a column header to sort by name, size or file count, click the
arrows or double-click a row to open a folder, and right-click a folder or
file to:

- open it or show it in Explorer / the file manager,
- copy its path,
- scan just that folder,
- move it to the Recycle Bin (after a confirmation).

The **View** menu switches between file size and **size on disk**, expands or
collapses everything, and turns the file list off (then each folder shows a
`[N files]` summary row instead, which saves memory on very large drives).
**View → Settings** also picks a light, dark or system theme and one of six
looks (Fluent, Canopy, Compact, Contrast, Catppuccin and Classic, see the
[theme gallery](docs/themes.md)); settings are remembered. **Help → About** shows the version. You can also start it with a
path: `arbol-gui D:\`.

On Windows, if Arbol isn't running as administrator, the status bar offers
**Restart as administrator** for the fast NTFS scan.

## Command line

```text
arbol [PATH] [OPTIONS]

  PATH                  Drive or folder to scan (default: current folder), e.g. C:\
                        A file path is read as an NTFS disk image.
  -d, --depth <N>       How many folder levels to show (default 1)
  -n, --top <N>         How many folders to show per level, or in total with --flat (default 20)
  -f, --flat            List the largest folders anywhere in the tree
      --on-disk         Rank by size on disk instead of file size
      --walk            Always list folders one by one (no fast NTFS scan)
      --mft             Only use the fast NTFS scan; fail if it isn't possible
  -x, --one-file-system Stay on the filesystem of PATH (Unix only)
  -j, --threads <N>     Worker threads (0 = one per CPU core)
```

Example:

```text
> arbol /usr -d 2 -n 3
      SIZE      %     FILES  FOLDER
   4.6 GiB  100.0%     84096  /usr
   2.1 GiB   46.4%     14649  ├─ lib
 895.3 MiB   19.1%      2645  │  ├─ x86_64-linux-gnu
 386.2 MiB    8.2%       415  │  ├─ llvm-18
 305.8 MiB    6.5%      2926  │  ├─ libreoffice
 ...
```

On Windows, run it from an **administrator terminal**: Arbol then reads the
NTFS Master File Table directly, which scans a whole drive in
seconds and includes folders that are normally access-denied. Without admin
rights, or on other filesystems, it falls back to listing folders one by one.

## Building

Needs [Rust](https://rustup.rs) 1.95 or newer (1.82 for the scanner and CLI alone).

```sh
cargo build --release      # target/release/arbol(.exe) and arbol-gui(.exe)
cargo test
```

Every push also builds Windows, Linux and macOS binaries in GitHub Actions
(see the run's *Artifacts*).

## Download

Ready-made builds for Windows, Linux and macOS (Intel and Apple Silicon) are
on the [Releases page](https://github.com/tokitaari/arbol/releases). Unzip
and run `arbol-gui` (desktop app) or `arbol` (command line). The builds are
not code-signed yet, so Windows SmartScreen and macOS Gatekeeper will warn the
first time (Windows: *More info → Run anyway*; macOS: right-click → *Open*).

Windows releases also include an installer (`…-setup.exe`) with a Start
menu entry and an uninstaller.

## Code signing and privacy

Windows builds will be signed through SignPath Foundation; see the
[code signing policy](CODE_SIGNING.md). Arbol sends no data anywhere: no
telemetry, no update check ([privacy policy](CODE_SIGNING.md#privacy-policy)).

## Making a release

See [docs/releasing.md](docs/releasing.md) for tagging a release, setting up
SignPath signing and the Microsoft Store (MSIX) package.

## Layout

- `crates/arbol-core`: the scanner library (parallel walk, folder tree, ranking, live progress, cancel).
- `crates/arbol-cli`: the `arbol` command line tool.
- `crates/arbol-gui`: the `arbol-gui` desktop app ([egui](https://github.com/emilk/egui)).

## How it works

**Fast NTFS scan** (Windows, administrator): Arbol opens the raw volume
(`\\.\C:`), reads the Master File Table sequentially in 4 MiB chunks and
rebuilds the folder tree from each file record's name, parent folder and
size. No folder is opened one by one. Hard links are counted once, sparse
and compressed files report their real size on disk, and NTFS system files
(`$MFT`, `$LogFile`, ...) show up at the drive root.

**Folder walk** (everywhere else): each folder is listed once; sub-folders are scanned in parallel on all CPU
cores. Symlinks and junctions are never followed, and on Unix hard-linked
files are counted once. Folders that cannot be read are marked
`[access denied]` and the scan carries on.

## Changes

See [CHANGELOG.md](CHANGELOG.md).

## License

GPL-3.0-or-later, see [LICENSE](LICENSE).
