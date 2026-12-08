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

use crate::node::{FileEntry, Metric, Node};
use crate::ntfs;

/// How to read the folder tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScanMethod {
    /// Use the fast NTFS scan where possible (Windows, NTFS drive,
    /// administrator), otherwise walk the folders.
    #[default]
    Auto,
    /// Always list folders one by one (works everywhere, no admin needed).
    Walk,
    /// Only use the fast NTFS scan; fail if it is not possible.
    Mft,
}

/// Settings for a scan.
#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    /// Do not descend into folders on a different filesystem/drive than the
    /// root (Unix only; like `du -x`).
    pub one_file_system: bool,
    /// Number of worker threads; 0 means one per CPU core.
    pub threads: usize,
    /// Fast NTFS scan or folder walk.
    pub method: ScanMethod,
    /// Also list every file (name and size) in [`Node::file_list`]. Uses
    /// more memory: roughly 100 bytes per file.
    pub keep_files: bool,
}

/// Live counters, updated while a scan runs. Safe to read from another
/// thread, e.g. to draw a progress bar.
#[derive(Debug, Default)]
pub struct Progress {
    files: AtomicU64,
    dirs: AtomicU64,
    bytes: AtomicU64,
    errors: AtomicU64,
    fast: AtomicBool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProgressSnapshot {
    pub files: u64,
    pub dirs: u64,
    pub bytes: u64,
    pub errors: u64,
    /// True if the fast NTFS scan was used.
    pub fast: bool,
}

impl Progress {
    pub fn snapshot(&self) -> ProgressSnapshot {
        ProgressSnapshot {
            files: self.files.load(Ordering::Relaxed),
            dirs: self.dirs.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
            errors: self.errors.load(Ordering::Relaxed),
            fast: self.fast.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn add(&self, files: u64, bytes: u64, dirs: u64) {
        self.files.fetch_add(files, Ordering::Relaxed);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
        self.dirs.fetch_add(dirs, Ordering::Relaxed);
    }

    pub(crate) fn add_error(&self) {
        self.errors.fetch_add(1, Ordering::Relaxed);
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
    keep_files: bool,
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

    /// Ask a running scan to stop soon. A folder walk then returns the
    /// partial tree; the fast NTFS scan returns an `Interrupted` error.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Scan `root` and return its folder tree, children sorted largest first.
    /// With [`ScanMethod::Auto`] this reads the NTFS Master File Table when it
    /// can (Windows, NTFS, administrator) and walks the folders otherwise.
    /// A fast scan reads the whole volume even for a sub-folder, so progress
    /// counts the whole drive. It also counts NTFS system files ($MFT, ...)
    /// at the drive root.
    /// `root` itself may be a symlink or junction (it is resolved, like
    /// `du -H`); links found inside the tree are never followed.
    /// Fails only if `root` itself is not a readable directory; errors deeper
    /// down are counted in [`Progress`] and flagged on the affected [`Node`].
    pub fn scan(&self, root: &Path) -> io::Result<Node> {
        if self.options.method != ScanMethod::Walk {
            match self.scan_fast(root) {
                Ok(tree) => return Ok(tree),
                Err(err) if self.options.method == ScanMethod::Mft => return Err(err),
                Err(err) if err.kind() == io::ErrorKind::Interrupted => {
                    return Err(err);
                }
                Err(_) => {} // fall back to walking
            }
        }
        self.walk(root)
    }

    /// Read an NTFS volume or disk image directly, from any `Read + Seek`
    /// source (on Windows `\\.\C:` needs administrator rights). Returns the
    /// tree of the whole volume.
    pub fn scan_ntfs<R: io::Read + io::Seek>(
        &self,
        volume: &mut R,
        root_name: &str,
    ) -> io::Result<Node> {
        let tree = ntfs::scan_volume(
            volume,
            root_name,
            self.options.keep_files,
            &self.progress,
            &self.cancel,
        )?;
        self.progress.fast.store(true, Ordering::Relaxed);
        Ok(tree)
    }

    fn scan_fast(&self, root: &Path) -> io::Result<Node> {
        // A regular file is treated as an NTFS disk image (any platform).
        if fs::metadata(root)?.is_file() {
            let mut file = io::BufReader::with_capacity(1 << 20, fs::File::open(root)?);
            return self.scan_ntfs(&mut file, &root.display().to_string());
        }
        self.scan_fast_dir(root)
    }

    #[cfg(windows)]
    fn scan_fast_dir(&self, root: &Path) -> io::Result<Node> {
        use std::path::{Component, Prefix};

        let full = fs::canonicalize(root)?;
        let mut comps = full.components();
        let letter = match comps.next() {
            Some(Component::Prefix(p)) => match p.kind() {
                Prefix::VerbatimDisk(d) | Prefix::Disk(d) => d as char,
                _ => return Err(io::Error::from(io::ErrorKind::Unsupported)),
            },
            _ => return Err(io::Error::from(io::ErrorKind::Unsupported)),
        };
        // Opening the raw volume fails without administrator rights.
        let volume = fs::File::open(format!(r"\\.\{letter}:"))?;
        let mut volume = io::BufReader::with_capacity(1 << 16, volume);
        let drive = format!(r"{letter}:\");
        let mut tree = self.scan_ntfs(&mut volume, &drive)?;

        // Narrow down to the requested folder.
        for comp in comps {
            let Component::Normal(name) = comp else {
                continue;
            };
            let name = name.to_string_lossy();
            let pos = tree
                .children
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(&name) || c.name == name)
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
            tree = tree.children.swap_remove(pos);
        }
        tree.name = root.display().to_string();
        Ok(tree)
    }

    #[cfg(not(windows))]
    fn scan_fast_dir(&self, _root: &Path) -> io::Result<Node> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "the fast NTFS scan of a folder is only available on Windows",
        ))
    }

    fn walk(&self, root: &Path) -> io::Result<Node> {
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
            keep_files: self.options.keep_files,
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
        if ctx.keep_files {
            node.file_list.push(FileEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                size: meta.len(),
                allocated: allocated_size(&meta),
            });
        }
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
