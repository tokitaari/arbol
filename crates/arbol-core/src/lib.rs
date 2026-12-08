//! Core of Arbol: scan a directory tree in parallel and rank folders by size.
//!
//! ```no_run
//! use arbol_core::{Scanner, ScanOptions};
//!
//! let scanner = Scanner::new(ScanOptions::default());
//! let tree = scanner.scan("C:\\".as_ref()).unwrap();
//! for child in &tree.children {
//!     println!("{:>12} {}", child.size, child.name);
//! }
//! ```

mod format;
mod node;
mod ntfs;
mod scan;

pub use format::format_size;
pub use node::{FileEntry, Metric, Node};
pub use scan::{Progress, ProgressSnapshot, ScanMethod, ScanOptions, Scanner};
