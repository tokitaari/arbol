use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::{Path, PathBuf};

/// Which size to rank by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Metric {
    /// Sum of file lengths (what Explorer calls "Size").
    #[default]
    Size,
    /// Space actually used on disk ("Size on disk"). On Windows this is
    /// currently the same as `Size`.
    Allocated,
}

/// One folder in the scanned tree. Files are not stored individually; their
/// sizes are added to the folder that contains them.
#[derive(Debug, Clone, Default)]
pub struct Node {
    /// Folder name (for the root: the path that was scanned).
    pub name: String,
    /// Total logical size of everything below this folder, in bytes.
    pub size: u64,
    /// Total allocated size of everything below this folder, in bytes.
    pub allocated: u64,
    /// Number of files below this folder (recursive).
    pub files: u64,
    /// Number of sub-folders below this folder (recursive).
    pub dirs: u64,
    /// True if this folder (or its listing) could not be read.
    pub error: bool,
    /// Sub-folders, sorted from largest to smallest by `size`.
    pub children: Vec<Node>,
}

impl Node {
    pub fn metric(&self, metric: Metric) -> u64 {
        match metric {
            Metric::Size => self.size,
            Metric::Allocated => self.allocated,
        }
    }

    /// Sort children (recursively) from largest to smallest; ties by name.
    pub fn sort_by(&mut self, metric: Metric) {
        self.children.sort_unstable_by(|a, b| {
            b.metric(metric)
                .cmp(&a.metric(metric))
                .then_with(|| a.name.cmp(&b.name))
        });
        for child in &mut self.children {
            child.sort_by(metric);
        }
    }

    /// The `n` largest folders anywhere in the tree (including this one),
    /// largest first, with their full paths. `root` is the path of `self`.
    pub fn largest(&self, root: &Path, n: usize, metric: Metric) -> Vec<(PathBuf, &Node)> {
        if n == 0 {
            return Vec::new();
        }
        // Min-heap of the best `n` seen so far. The counter keeps ordering
        // stable and avoids comparing nodes.
        let mut heap: BinaryHeap<Reverse<(u64, Reverse<usize>)>> = BinaryHeap::new();
        let mut found: Vec<(PathBuf, &Node)> = Vec::new();
        let mut stack: Vec<(PathBuf, &Node)> = vec![(root.to_path_buf(), self)];
        while let Some((path, node)) = stack.pop() {
            for child in &node.children {
                stack.push((path.join(&child.name), child));
            }
            let key = node.metric(metric);
            if heap.len() < n {
                heap.push(Reverse((key, Reverse(found.len()))));
                found.push((path, node));
            } else if let Some(Reverse((min, _))) = heap.peek() {
                if key > *min {
                    heap.pop();
                    heap.push(Reverse((key, Reverse(found.len()))));
                    found.push((path, node));
                }
            }
        }
        let mut out: Vec<(PathBuf, &Node)> = heap
            .into_iter()
            .map(|Reverse((_, Reverse(i)))| found[i].clone())
            .collect();
        out.sort_by(|a, b| {
            b.1.metric(metric)
                .cmp(&a.1.metric(metric))
                .then_with(|| a.0.cmp(&b.0))
        });
        out
    }
}
