use tuidiskstat::tree::{FileTree, NodeKind, ScanState};
use std::ffi::OsString;
use std::path::PathBuf;

#[test]
fn test_new_tree_has_root() {
    let tree = FileTree::new(PathBuf::from("/home"));
    let root = tree.node(tree.root());
    assert_eq!(root.name, OsString::from("/home"));
    assert_eq!(root.kind, NodeKind::Directory);
    assert_eq!(root.size, 0);
    assert_eq!(root.scan_state, ScanState::Pending);
    assert!(root.children.is_empty());
    assert!(root.parent.is_none());
}

#[test]
fn test_add_file_child() {
    let mut tree = FileTree::new(PathBuf::from("/home"));
    let root = tree.root();
    let child = tree.add_child(root, OsString::from("file.txt"), NodeKind::File, 1024);
    let child_node = tree.node(child);
    assert_eq!(child_node.name, OsString::from("file.txt"));
    assert_eq!(child_node.size, 1024);
    assert_eq!(child_node.kind, NodeKind::File);
    assert_eq!(child_node.parent, Some(root));

    let root_node = tree.node(root);
    assert!(root_node.children.contains(&child));
}

#[test]
fn test_size_propagation() {
    let mut tree = FileTree::new(PathBuf::from("/home"));
    let root = tree.root();
    let dir = tree.add_child(root, OsString::from("docs"), NodeKind::Directory, 0);
    tree.add_child(dir, OsString::from("a.txt"), NodeKind::File, 100);
    tree.add_child(dir, OsString::from("b.txt"), NodeKind::File, 200);

    tree.propagate_sizes();

    assert_eq!(tree.node(dir).size, 300);
    assert_eq!(tree.node(root).size, 300);
}

#[test]
fn test_full_path_reconstruction() {
    let mut tree = FileTree::new(PathBuf::from("/home"));
    let root = tree.root();
    let dir = tree.add_child(root, OsString::from("docs"), NodeKind::Directory, 0);
    let file = tree.add_child(dir, OsString::from("readme.md"), NodeKind::File, 50);

    let path = tree.full_path(file);
    assert_eq!(path, PathBuf::from("/home/docs/readme.md"));
}

#[test]
fn test_remove_node() {
    let mut tree = FileTree::new(PathBuf::from("/home"));
    let root = tree.root();
    let child = tree.add_child(root, OsString::from("file.txt"), NodeKind::File, 500);

    tree.remove_node(child);
    tree.propagate_sizes();

    let root_node = tree.node(root);
    assert!(!root_node.children.contains(&child));
    assert_eq!(root_node.size, 0);
}

#[test]
fn test_sorted_children_by_size() {
    let mut tree = FileTree::new(PathBuf::from("/home"));
    let root = tree.root();
    let small = tree.add_child(root, OsString::from("small.txt"), NodeKind::File, 10);
    let big = tree.add_child(root, OsString::from("big.txt"), NodeKind::File, 1000);
    let med = tree.add_child(root, OsString::from("med.txt"), NodeKind::File, 500);

    let sorted = tree.children_sorted_by_size(root);
    assert_eq!(sorted, vec![big, med, small]);
}

#[test]
fn test_set_scan_state() {
    let mut tree = FileTree::new(PathBuf::from("/home"));
    let root = tree.root();
    tree.set_scan_state(root, ScanState::Scanning);
    assert_eq!(tree.node(root).scan_state, ScanState::Scanning);
    tree.set_scan_state(root, ScanState::Complete);
    assert_eq!(tree.node(root).scan_state, ScanState::Complete);
}

#[test]
fn test_node_count_and_file_count() {
    let mut tree = FileTree::new(PathBuf::from("/home"));
    let root = tree.root();
    let dir = tree.add_child(root, OsString::from("docs"), NodeKind::Directory, 0);
    tree.add_child(dir, OsString::from("a.txt"), NodeKind::File, 100);
    tree.add_child(dir, OsString::from("b.txt"), NodeKind::File, 200);
    tree.add_child(root, OsString::from("c.txt"), NodeKind::File, 50);

    assert_eq!(tree.node_count(), 5); // root + docs + 3 files
    assert_eq!(tree.file_count(), 3);
}

#[test]
fn test_symlinks_dont_inflate_size() {
    let mut tree = FileTree::new(PathBuf::from("/home"));
    let root = tree.root();
    let dir = tree.add_child(root, OsString::from("docs"), NodeKind::Directory, 0);
    tree.add_child(dir, OsString::from("real.txt"), NodeKind::File, 1000);
    // Symlink has size 0 — just like the scanner reports
    tree.add_child(dir, OsString::from("link.txt"), NodeKind::Symlink, 0);

    tree.propagate_sizes();

    // Only the real file's size should propagate
    assert_eq!(tree.node(dir).size, 1000);
    assert_eq!(tree.node(root).size, 1000);
}
