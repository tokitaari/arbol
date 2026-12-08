use std::fs;
use std::path::Path;

use arbol_core::{Metric, ScanMethod, ScanOptions, Scanner};

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

/// These tests cover the folder walk; the fast NTFS scan has its own tests.
fn walker() -> Scanner {
    Scanner::new(ScanOptions {
        method: ScanMethod::Walk,
        ..ScanOptions::default()
    })
}

fn sample() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("top.txt"), 10);
    write(&root.join("big/a.bin"), 5000);
    write(&root.join("big/nested/b.bin"), 3000);
    write(&root.join("small/c.bin"), 100);
    fs::create_dir_all(root.join("empty")).unwrap();
    dir
}

#[test]
fn sums_sizes_and_counts() {
    let dir = sample();
    let tree = walker().scan(dir.path()).unwrap();
    assert_eq!(tree.size, 8110);
    assert_eq!(tree.files, 4);
    assert_eq!(tree.dirs, 4);

    let big = &tree.children[0];
    assert_eq!(big.name, "big");
    assert_eq!(big.size, 8000);
    assert_eq!(big.files, 2);
    assert_eq!(big.dirs, 1);
    assert_eq!(big.children[0].name, "nested");
    assert_eq!(big.children[0].size, 3000);
}

#[test]
fn ranks_largest_first() {
    let dir = sample();
    let tree = walker().scan(dir.path()).unwrap();
    let names: Vec<_> = tree.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["big", "small", "empty"]);

    let flat = tree.largest(dir.path(), 3, Metric::Size);
    let paths: Vec<_> = flat
        .iter()
        .map(|(p, _)| p.strip_prefix(dir.path()).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        paths,
        [Path::new(""), Path::new("big"), Path::new("big/nested")]
    );
}

#[test]
fn progress_matches_result() {
    let dir = sample();
    let scanner = walker();
    let tree = scanner.scan(dir.path()).unwrap();
    let p = scanner.progress().snapshot();
    assert_eq!(p.files, tree.files);
    assert_eq!(p.bytes, tree.size);
    assert_eq!(p.dirs, tree.dirs + 1);
    assert_eq!(p.errors, 0);
}

#[test]
fn rejects_missing_and_file_roots() {
    let dir = sample();
    let scanner = walker();
    assert!(scanner.scan(&dir.path().join("nope")).is_err());
    assert!(scanner.scan(&dir.path().join("top.txt")).is_err());
}

#[cfg(unix)]
#[test]
fn skips_symlinks_and_counts_hard_links_once() {
    let dir = sample();
    let root = dir.path();
    std::os::unix::fs::symlink(root.join("big"), root.join("link-to-big")).unwrap();
    std::os::unix::fs::symlink(root, root.join("small/loop")).unwrap();
    fs::hard_link(root.join("big/a.bin"), root.join("small/a-again.bin")).unwrap();

    let tree = walker().scan(root).unwrap();
    assert_eq!(tree.size, 8110);
    assert_eq!(tree.files, 4);
}

#[test]
fn cancel_returns_partial_tree() {
    let dir = sample();
    let scanner = walker();
    scanner.cancel();
    let tree = scanner.scan(dir.path()).unwrap();
    assert_eq!(tree.files, 0);
    assert!(scanner.is_cancelled());
}

#[test]
fn keeps_files_when_asked() {
    let dir = sample();
    let tree = Scanner::new(ScanOptions {
        method: ScanMethod::Walk,
        keep_files: true,
        ..ScanOptions::default()
    })
    .scan(dir.path())
    .unwrap();
    let names: Vec<_> = tree.file_list.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["top.txt"]);
    assert_eq!(tree.file_list[0].size, 10);
    let big = &tree.children[0];
    assert_eq!(big.file_list.len(), 1);
    assert_eq!(big.file_list[0].name, "a.bin");
    assert_eq!(big.children[0].file_list[0].size, 3000);

    // Off by default.
    let tree = walker().scan(dir.path()).unwrap();
    assert!(tree.file_list.is_empty());
}
