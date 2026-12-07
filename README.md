# arbol

Directory tree with the total size of folders: scan a drive quickly and rank
its folders from largest to smallest, like WizTree or TreeSize.

Windows first; Linux and macOS work too.

> Status: early. This is the scanner core and a command line tool. A desktop
> app and a faster NTFS scan for Windows are next.

## Usage

```text
arbol [PATH] [OPTIONS]

  PATH                  Drive or folder to scan (default: current folder), e.g. C:\
  -d, --depth <N>       How many folder levels to show (default 1)
  -n, --top <N>         How many folders to show per level, or in total with --flat (default 20)
  -f, --flat            List the largest folders anywhere in the tree
      --on-disk         Rank by size on disk instead of file size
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

On Windows, run it from an administrator terminal to also see folders that
need admin rights (such as `C:\Windows\WinSxS` parts and other users' profiles).

## Building

Needs [Rust](https://rustup.rs) 1.82 or newer.

```sh
cargo build --release      # binary in target/release/arbol(.exe)
cargo test
```

Every push also builds Windows, Linux and macOS binaries in GitHub Actions
(see the run's *Artifacts*).

## Layout

- `crates/arbol-core`: the scanner library (parallel walk, folder tree, ranking, live progress, cancel).
- `crates/arbol-cli`: the `arbol` command line tool.

## How it works

Each folder is listed once; sub-folders are scanned in parallel on all CPU
cores. Symlinks and junctions are never followed, and on Unix hard-linked
files are counted once. Folders that cannot be read are marked
`[access denied]` and the scan carries on.

## License

GPL-3.0-or-later, see [LICENSE](LICENSE).
