use std::io::{Cursor, Read};

use arbol_core::{Metric, Node, ScanMethod, ScanOptions, Scanner};

/// Image built by tests/data/make-ntfs-fixture.sh.
fn fixture() -> Cursor<Vec<u8>> {
    let gz = include_bytes!("data/ntfs-fixture.img.gz");
    let mut img = Vec::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_end(&mut img)
        .unwrap();
    Cursor::new(img)
}

fn child<'a>(node: &'a Node, name: &str) -> &'a Node {
    node.children
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no folder {name} in {}", node.name))
}

#[test]
fn reads_folder_tree_from_mft() {
    let scanner = Scanner::new(ScanOptions::default());
    let tree = scanner.scan_ntfs(&mut fixture(), "X:\\").unwrap();
    assert_eq!(tree.name, "X:\\");

    let big = child(&tree, "big");
    // a.bin 300000 + sparse.bin 10 MiB + nested (200000 + 300 * 100)
    assert_eq!(big.size, 300_000 + 10 * 1024 * 1024 + 230_000);
    assert_eq!(big.files, 303);
    let nested = child(big, "nested");
    assert_eq!(nested.size, 230_000);
    assert_eq!(nested.files, 301);

    // The sparse file takes almost no space on disk.
    assert!(big.allocated < 1024 * 1024, "allocated {}", big.allocated);

    // deep/hardlink.bin is a second name of big/a.bin: counted once.
    let deep = child(&tree, "deep");
    assert_eq!(deep.size, 4096);
    assert_eq!(deep.files, 1);
    let d = child(child(child(child(deep, "a"), "b"), "c"), "d");
    assert_eq!(d.size, 4096);

    assert_eq!(child(&tree, "Ünïcode Ordner").size, 1000);
    assert_eq!(child(&tree, "empty").size, 0);

    // Largest first.
    assert_eq!(tree.children[0].name, "big");
    let sizes: Vec<_> = tree.children.iter().map(|c| c.size).collect();
    assert!(sizes.windows(2).all(|w| w[0] >= w[1]));

    // Root also holds NTFS's own system files ($MFT, $LogFile, ...).
    assert!(tree.size > big.size + deep.size + 1000 + 5);
    assert!(tree.metric(Metric::Allocated) > 0);

    let p = scanner.progress().snapshot();
    assert!(p.fast);
    assert_eq!(p.files, tree.files);
}

#[test]
fn image_file_path_uses_fast_scan() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("disk.img");
    std::fs::write(&path, fixture().into_inner()).unwrap();
    let scanner = Scanner::new(ScanOptions::default());
    let tree = scanner.scan(&path).unwrap();
    assert_eq!(child(&tree, "big").files, 303);
    assert!(scanner.progress().snapshot().fast);
}

#[test]
fn cancel_stops_fast_scan() {
    let scanner = Scanner::new(ScanOptions::default());
    scanner.cancel();
    let err = scanner.scan_ntfs(&mut fixture(), "X:\\").unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::Interrupted);
}

#[test]
fn mft_only_fails_on_non_ntfs() {
    let dir = tempfile::tempdir().unwrap();
    let scanner = Scanner::new(ScanOptions {
        method: ScanMethod::Mft,
        ..ScanOptions::default()
    });
    // On Linux/macOS a folder can't be read via the MFT; on Windows this
    // only works as administrator.
    if !cfg!(windows) {
        assert!(scanner.scan(dir.path()).is_err());
    }
    let file = dir.path().join("not-ntfs.img");
    std::fs::write(&file, vec![0u8; 4096]).unwrap();
    assert!(scanner.scan(&file).is_err());
}

/// On Windows, compare the fast scan with the folder walk on a real drive.
/// GitHub's Windows runners are administrators, so this runs in CI.
#[cfg(windows)]
#[test]
fn fast_scan_matches_walk_on_real_drive() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("x/y")).unwrap();
    std::fs::write(root.join("x/a.bin"), vec![1u8; 123_456]).unwrap();
    std::fs::write(root.join("x/y/b.bin"), vec![2u8; 7_890]).unwrap();
    std::fs::write(root.join("c.txt"), b"hi").unwrap();

    let fast = Scanner::new(ScanOptions {
        method: ScanMethod::Mft,
        ..ScanOptions::default()
    });
    let tree = match fast.scan(root) {
        Ok(tree) => tree,
        Err(err) => {
            eprintln!("skipping: fast scan not available here: {err}");
            return;
        }
    };
    let walked = Scanner::new(ScanOptions {
        method: ScanMethod::Walk,
        ..ScanOptions::default()
    })
    .scan(root)
    .unwrap();
    assert_eq!(tree.size, walked.size);
    assert_eq!(tree.files, walked.files);
    assert_eq!(tree.dirs, walked.dirs);
    assert_eq!(child(&tree, "x").size, 123_456 + 7_890);
}

#[test]
fn keeps_files_from_mft_when_asked() {
    let scanner = Scanner::new(ScanOptions {
        keep_files: true,
        ..ScanOptions::default()
    });
    let tree = scanner.scan_ntfs(&mut fixture(), "X:\\").unwrap();
    let big = child(&tree, "big");
    let names: Vec<_> = big.file_list.iter().map(|f| f.name.as_str()).collect();
    // Largest first: the 10 MiB sparse file, then a.bin.
    assert_eq!(names, ["sparse.bin", "a.bin"]);
    assert!(big.file_list[0].allocated < 1024 * 1024);
    assert_eq!(child(big, "nested").file_list.len(), 301);
    // The hard link shows up once, under one of its names only.
    assert!(child(&tree, "deep").file_list.is_empty());
    assert!(tree
        .file_list
        .iter()
        .any(|f| f.name == "top.txt" && f.size == 5));
    assert!(tree.file_list.iter().any(|f| f.name == "$MFT"));
}
