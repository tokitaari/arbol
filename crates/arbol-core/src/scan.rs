#[cfg(unix)]
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
#[cfg(unix)]
use std::sync::Mutex;

use rayon::prelude::*;

use crate::node::{Metric, Node};

/// Settings for a scan.
#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    /// Do not descend into folders on a different filesystem/drive than the
    /// root (Unix only; like `du -x`).
    pub one_file_system: bool,
    /// Number of worker threads; 0 means one per CPU core.
    pub threads: usize,
}

/// Live counters, updated while a scan runs. Safe to read from another
/// thread, e.g. to draw a progress bar.
#[derive(Debug, Default)]
pub struct Progress {
    files: AtomicU64,
    dirs: AtomicU64,
    bytes: AtomicU64,
    errors: AtomicU64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProgressSnapshot {
    pub files: u64,
    pub dirs: u64,
    pub bytes: u64,
    pub errors: u64,
}

impl Progress {
    pub fn snapshot(&self) -> ProgressSnapshot {
        ProgressSnapshot {
            files: self.files.load(Ordering::Relaxed),
            dirs: self.dirs.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
            errors: self.errors.load(Ordering::Relaxed),
        }
    }
}

/// Scans directory trees. Cheap to share: progress and cancel flag are
/// reference counted so a UI thread can watch or stop a running scan.
#[derive(Debug, Clone)]
pub struct Scanner {
    options: ScanOptions,
    progress: Arc<Progress>,
    cancel: Arc<AtomicBool>,
}

struct Ctx<'a> {
    progress: &'a Progress,
    cancel: &'a AtomicBool,
    /// Device of the root, when `one_file_system` is set.
    root_dev: Option<u64>,
    /// (device, inode) of files with more than one hard link, so they are
    /// only counted once.
    #[cfg(unix)]
    seen_links: Mutex<HashSet<(u64, u64)>>,
}

impl Scanner {
    pub fn new(options: ScanOptions) -> Self {
        Scanner {
            options,
            progress: Arc::default(),
            cancel: Arc::default(),
        }
    }

    pub fn progress(&self) -> Arc<Progress> {
        Arc::clone(&self.progress)
    }

    /// Ask a running scan to stop soon. `scan` then returns the partial tree.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Scan `root` and return its folder tree, children sorted largest first.
    /// `root` itself may be a symlink or junction (it is resolved, like
    /// `du -H`); links found inside the tree are never followed.
    /// Fails only if `root` itself is not a readable directory; errors deeper
    /// down are counted in [`Progress`] and flagged on the affected [`Node`].
    pub fn scan(&self, root: &Path) -> io::Result<Node> {
        let meta = fs::metadata(root)?;
        if !meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} is not a directory", root.display()),
            ));
        }
        // Surface "access denied" on the root itself as an error.
        fs::read_dir(root)?;

        let ctx = Ctx {
            progress: &self.progress,
            cancel: &self.cancel,
            root_dev: if self.options.one_file_system {
                device_of(&meta)
            } else {
                None
            },
            #[cfg(unix)]
            seen_links: Mutex::default(),
        };

        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(self.options.threads)
            .thread_name(|i| format!("arbol-scan-{i}"))
            .build()
            .map_err(io::Error::other)?;

        let mut tree = pool.install(|| scan_dir(root, &ctx));
        tree.name = root.display().to_string();
        tree.sort_by(Metric::Size);
        Ok(tree)
    }
}

fn scan_dir(path: &Path, ctx: &Ctx) -> Node {
    let mut node = Node {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        ..Node::default()
    };
    ctx.progress.dirs.fetch_add(1, Ordering::Relaxed);

    if ctx.cancel.load(Ordering::Relaxed) {
        return node;
    }

    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(_) => {
            node.error = true;
            ctx.progress.errors.fetch_add(1, Ordering::Relaxed);
            return node;
        }
    };

    let mut subdirs = Vec::new();
    let (mut files, mut bytes, mut allocated) = (0u64, 0u64, 0u64);

    for entry in entries {
        let Ok(entry) = entry else {
            node.error = true;
            ctx.progress.errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        // On Windows file_type() and metadata() come from the directory
        // listing itself, so no extra system call per file.
        let Ok(file_type) = entry.file_type() else {
            node.error = true;
            ctx.progress.errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        if file_type.is_symlink() {
            // Never follow symlinks or junctions: avoids loops and double
            // counting. The link itself takes (almost) no space.
            continue;
        }
        if file_type.is_dir() {
            subdirs.push(entry.path());
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            node.error = true;
            ctx.progress.errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        if is_extra_hard_link(&meta, ctx) {
            continue;
        }
        files += 1;
        bytes += meta.len();
        allocated += allocated_size(&meta);
    }

    ctx.progress.files.fetch_add(files, Ordering::Relaxed);
    ctx.progress.bytes.fetch_add(bytes, Ordering::Relaxed);

    if let Some(root_dev) = ctx.root_dev {
        subdirs.retain(|p| {
            fs::symlink_metadata(p)
                .ok()
                .and_then(|m| device_of(&m))
                .is_none_or(|dev| dev == root_dev)
        });
    }

    node.children = subdirs.par_iter().map(|sub| scan_dir(sub, ctx)).collect();

    node.files = files;
    node.size = bytes;
    node.allocated = allocated;
    for child in &node.children {
        node.files += child.files;
        node.dirs += child.dirs + 1;
        node.size += child.size;
        node.allocated += child.allocated;
    }
    node
}

#[cfg(unix)]
fn device_of(meta: &fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(meta.dev())
}

#[cfg(not(unix))]
fn device_of(_meta: &fs::Metadata) -> Option<u64> {
    None
}

#[cfg(unix)]
fn allocated_size(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.blocks() * 512
}

#[cfg(not(unix))]
fn allocated_size(meta: &fs::Metadata) -> u64 {
    meta.len()
}

/// True if this file is a hard link whose inode was already counted.
#[cfg(unix)]
fn is_extra_hard_link(meta: &fs::Metadata, ctx: &Ctx) -> bool {
    use std::os::unix::fs::MetadataExt;
    if meta.nlink() <= 1 {
        return false;
    }
    let mut seen = ctx.seen_links.lock().unwrap_or_else(|e| e.into_inner());
    !seen.insert((meta.dev(), meta.ino()))
}

#[cfg(not(unix))]
fn is_extra_hard_link(_meta: &fs::Metadata, _ctx: &Ctx) -> bool {
    false
}
