//! UI-independent helpers for the folder table: sorting, which rows are
//! visible, and removing a deleted folder from the tree.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use arbol_core::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Size,
    Allocated,
    Name,
    Files,
}

/// Sort children recursively: sizes and counts largest first, names A to Z.
pub fn sort_tree(node: &mut Node, key: SortKey) {
    match key {
        SortKey::Size => node.children.sort_by_key(|c| Reverse(c.size)),
        SortKey::Allocated => node.children.sort_by_key(|c| Reverse(c.allocated)),
        SortKey::Files => node.children.sort_by_key(|c| Reverse(c.files)),
        SortKey::Name => node.children.sort_by_key(|c| c.name.to_lowercase()),
    }
    for child in &mut node.children {
        sort_tree(child, key);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKind {
    /// A folder; `index` leads from the root to it.
    Folder,
    /// The files directly inside the parent folder, shown as one row.
    Files,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    /// Child indices from the root to this folder (or to the parent folder of
    /// a `Files` row).
    pub index: Vec<usize>,
    pub path: PathBuf,
    pub depth: usize,
}

/// Files directly inside `node` (not in sub-folders): (size, allocated, count).
pub fn own_files(node: &Node) -> (u64, u64, u64) {
    let (mut size, mut allocated, mut files) = (node.size, node.allocated, node.files);
    for c in &node.children {
        size = size.saturating_sub(c.size);
        allocated = allocated.saturating_sub(c.allocated);
        files = files.saturating_sub(c.files);
    }
    (size, allocated, files)
}

/// Rows to show: the root, and the children of every expanded folder.
pub fn visible_rows(root: &Node, root_path: &Path, expanded: &HashSet<PathBuf>) -> Vec<Row> {
    let mut rows = Vec::new();
    push_rows(
        root,
        root_path.to_path_buf(),
        Vec::new(),
        0,
        expanded,
        &mut rows,
    );
    rows
}

fn push_rows(
    node: &Node,
    path: PathBuf,
    index: Vec<usize>,
    depth: usize,
    expanded: &HashSet<PathBuf>,
    rows: &mut Vec<Row>,
) {
    let is_open = expanded.contains(&path);
    rows.push(Row {
        kind: RowKind::Folder,
        index: index.clone(),
        path: path.clone(),
        depth,
    });
    if !is_open {
        return;
    }
    for (i, child) in node.children.iter().enumerate() {
        let mut child_index = index.clone();
        child_index.push(i);
        push_rows(
            child,
            path.join(&child.name),
            child_index,
            depth + 1,
            expanded,
            rows,
        );
    }
    if own_files(node).2 > 0 {
        rows.push(Row {
            kind: RowKind::Files,
            index,
            path,
            depth: depth + 1,
        });
    }
}

pub fn node_at<'a>(root: &'a Node, index: &[usize]) -> Option<&'a Node> {
    index.iter().try_fold(root, |n, &i| n.children.get(i))
}

/// Remove the folder at `index` (not the root) and subtract its size and
/// counts from every folder above it.
pub fn remove_at(root: &mut Node, index: &[usize]) -> Option<Node> {
    let (&last, parents) = index.split_last()?;
    let removed = {
        let mut node = &mut *root;
        for &i in parents {
            node = node.children.get_mut(i)?;
        }
        if last >= node.children.len() {
            return None;
        }
        node.children.remove(last)
    };
    let subtract = |node: &mut Node| {
        node.size = node.size.saturating_sub(removed.size);
        node.allocated = node.allocated.saturating_sub(removed.allocated);
        node.files = node.files.saturating_sub(removed.files);
        node.dirs = node.dirs.saturating_sub(removed.dirs + 1);
    };
    let mut node = root;
    for &i in parents {
        subtract(node);
        node = &mut node.children[i];
    }
    subtract(node);
    Some(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, size: u64, files: u64, children: Vec<Node>) -> Node {
        let mut n = Node {
            name: name.into(),
            size,
            allocated: size,
            files,
            ..Node::default()
        };
        for c in children {
            n.size += c.size;
            n.allocated += c.allocated;
            n.files += c.files;
            n.dirs += c.dirs + 1;
            n.children.push(c);
        }
        n
    }

    fn sample() -> Node {
        folder(
            "root",
            5,
            1,
            vec![
                folder("big", 0, 0, vec![folder("inner", 100, 2, vec![])]),
                folder("small", 10, 1, vec![]),
            ],
        )
    }

    #[test]
    fn rows_follow_expanded_set() {
        let tree = sample();
        let root = PathBuf::from("/r");
        let mut open = HashSet::new();
        assert_eq!(visible_rows(&tree, &root, &open).len(), 1);

        open.insert(root.clone());
        let rows = visible_rows(&tree, &root, &open);
        let paths: Vec<_> = rows
            .iter()
            .map(|r| (r.path.clone(), r.kind.clone()))
            .collect();
        assert_eq!(
            paths,
            [
                (root.clone(), RowKind::Folder),
                (root.join("big"), RowKind::Folder),
                (root.join("small"), RowKind::Folder),
                (root.clone(), RowKind::Files),
            ]
        );

        open.insert(root.join("big"));
        let rows = visible_rows(&tree, &root, &open);
        assert_eq!(rows[2].path, root.join("big/inner"));
        assert_eq!(rows[2].index, [0, 0]);
        assert_eq!(rows[2].depth, 2);
        // "big" has no files of its own, so no Files row under it.
        assert_eq!(rows[3].path, root.join("small"));
    }

    #[test]
    fn own_files_excludes_subfolders() {
        let tree = sample();
        assert_eq!(own_files(&tree), (5, 5, 1));
        assert_eq!(own_files(&tree.children[0]), (0, 0, 0));
    }

    #[test]
    fn remove_updates_ancestors() {
        let mut tree = sample();
        let removed = remove_at(&mut tree, &[0, 0]).unwrap();
        assert_eq!(removed.name, "inner");
        assert_eq!(tree.size, 15);
        assert_eq!(tree.files, 2);
        assert_eq!(tree.dirs, 2);
        assert_eq!(tree.children[0].size, 0);
        assert_eq!(tree.children[0].dirs, 0);
        assert!(remove_at(&mut tree, &[]).is_none());
        assert!(remove_at(&mut tree, &[7]).is_none());
    }

    #[test]
    fn sorts_by_key() {
        let mut tree = sample();
        sort_tree(&mut tree, SortKey::Name);
        assert_eq!(tree.children[0].name, "big");
        sort_tree(&mut tree, SortKey::Files);
        assert_eq!(tree.children[0].name, "big");
        tree.children[1].files = 50;
        sort_tree(&mut tree, SortKey::Files);
        assert_eq!(tree.children[0].name, "small");
    }
}
