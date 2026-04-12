# tuidiskstat Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a cross-platform TUI disk usage analyzer with treemap visualization, progressive scanning, and interactive file operations.

**Architecture:** Single Rust binary crate with clean module boundaries. Parallel filesystem scanning feeds an arena-based tree via channels. Ratatui renders a squarified treemap with Unicode half-block characters. File operations (delete/move/open) run in background threads.

**Tech Stack:** Rust, ratatui, crossterm, jwalk, crossbeam-channel, trash, arboard, clap

---

## File Structure

```
Cargo.toml                — Dependencies and binary config
src/
  main.rs                 — CLI parsing (clap), app setup, terminal init/restore
  app.rs                  — App state struct, event loop, tick handler, mode management
  tree.rs                 — Arena-based FileTree, Node, NodeKind, ScanState, size propagation
  scanner.rs              — ScanEntry message type, spawn_scanner() using jwalk + crossbeam
  treemap.rs              — squarify() layout algorithm, LayoutRect output type
  platform.rs             — should_skip(), is_special_dir(), open_in_default_app()
  input.rs                — Action enum, key_to_action() mapping, mode-aware dispatch
  operations.rs           — trash_items(), permanent_delete(), move_items(), copy_path()
  ui/
    mod.rs                — draw() top-level render dispatch
    treemap.rs            — TreemapWidget, half-block rendering, highlight, labels
    tree_panel.rs         — TreePanelWidget, directory tree with size bars
    status_bar.rs         — StatusBarWidget, scan progress, path, size
    command.rs            — CommandWidget, command palette with tab-completion
    dialog.rs             — DialogWidget, confirmation prompts, help overlay, detail popup
tests/
  tree_tests.rs           — Unit tests for arena tree operations
  treemap_tests.rs        — Unit tests for squarify layout algorithm
  scanner_tests.rs        — Integration tests for scanner with temp directories
  operations_tests.rs     — Tests for file operations with temp directories
  platform_tests.rs       — Tests for platform skip rules
```

---

### Task 1: Project Scaffolding

**Files:**
- Create: `Cargo.toml`
- Create: `src/main.rs`
- Create: `.gitignore`

- [ ] **Step 1: Initialize Cargo project**

Run:
```bash
cd /Volumes/External/Users/chris/github/tuidiskstat
cargo init --name tuidiskstat
```
Expected: `Created binary (application) package`

- [ ] **Step 2: Replace Cargo.toml with full dependencies**

Write `Cargo.toml`:

```toml
[package]
name = "tuidiskstat"
version = "0.1.0"
edition = "2021"
description = "A TUI disk usage analyzer with treemap visualization"

[dependencies]
ratatui = "0.29"
crossterm = "0.28"
jwalk = "0.8"
crossbeam-channel = "0.5"
trash = "5"
arboard = "3"
clap = { version = "4", features = ["derive"] }
directories = "6"
glob = "0.3"

[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 3: Write minimal main.rs that compiles**

Write `src/main.rs`:

```rust
fn main() {
    println!("tuidiskstat");
}
```

- [ ] **Step 4: Add .gitignore**

Write `.gitignore`:

```
/target
.superpowers/
```

- [ ] **Step 5: Verify it compiles**

Run: `cargo build`
Expected: `Compiling tuidiskstat` ... `Finished`

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock src/main.rs .gitignore
git commit -m "feat: scaffold project with dependencies"
```

---

### Task 2: Arena-Based File Tree

**Files:**
- Create: `src/tree.rs`
- Create: `tests/tree_tests.rs`
- Modify: `src/main.rs` (add module declaration)

- [ ] **Step 1: Write failing tests for tree basics**

Write `tests/tree_tests.rs`:

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test tree_tests 2>&1 | head -20`
Expected: compilation error — module `tree` not found

- [ ] **Step 3: Implement tree.rs**

Write `src/tree.rs`:

```rust
use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    File,
    Directory,
    Symlink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanState {
    Pending,
    Scanning,
    Complete,
}

#[derive(Debug)]
pub struct Node {
    pub name: OsString,
    pub size: u64,
    pub kind: NodeKind,
    pub children: Vec<usize>,
    pub parent: Option<usize>,
    pub scan_state: ScanState,
}

pub struct FileTree {
    nodes: Vec<Node>,
    root: usize,
}

impl FileTree {
    pub fn new(root_path: PathBuf) -> Self {
        let root_name = OsString::from(root_path.as_os_str());
        let root = Node {
            name: root_name,
            size: 0,
            kind: NodeKind::Directory,
            children: Vec::new(),
            parent: None,
            scan_state: ScanState::Pending,
        };
        FileTree {
            nodes: vec![root],
            root: 0,
        }
    }

    pub fn root(&self) -> usize {
        self.root
    }

    pub fn node(&self, index: usize) -> &Node {
        &self.nodes[index]
    }

    pub fn node_mut(&mut self, index: usize) -> &mut Node {
        &mut self.nodes[index]
    }

    pub fn add_child(
        &mut self,
        parent: usize,
        name: OsString,
        kind: NodeKind,
        size: u64,
    ) -> usize {
        let index = self.nodes.len();
        let node = Node {
            name,
            size,
            kind,
            children: Vec::new(),
            parent: Some(parent),
            scan_state: if kind == NodeKind::Directory {
                ScanState::Pending
            } else {
                ScanState::Complete
            },
        };
        self.nodes.push(node);
        self.nodes[parent].children.push(index);
        index
    }

    pub fn propagate_sizes(&mut self) {
        // Bottom-up: reset directory sizes, then accumulate from leaves
        for i in 0..self.nodes.len() {
            if self.nodes[i].kind == NodeKind::Directory {
                self.nodes[i].size = 0;
            }
        }
        // Walk in reverse (children are always after parents in arena order)
        for i in (0..self.nodes.len()).rev() {
            if let Some(parent) = self.nodes[i].parent {
                let child_size = self.nodes[i].size;
                self.nodes[parent].size += child_size;
            }
        }
    }

    pub fn full_path(&self, index: usize) -> PathBuf {
        let mut components = Vec::new();
        let mut current = index;
        loop {
            components.push(&self.nodes[current].name);
            match self.nodes[current].parent {
                Some(p) => current = p,
                None => break,
            }
        }
        components.reverse();
        let mut path = PathBuf::from(components[0]);
        for component in &components[1..] {
            path.push(component);
        }
        path
    }

    pub fn remove_node(&mut self, index: usize) {
        if let Some(parent) = self.nodes[index].parent {
            self.nodes[parent].children.retain(|&c| c != index);
        }
        // Mark as removed by clearing children (we don't compact the arena)
        self.nodes[index].children.clear();
        self.nodes[index].size = 0;
        self.nodes[index].parent = None;
    }

    pub fn children_sorted_by_size(&self, index: usize) -> Vec<usize> {
        let mut children = self.nodes[index].children.clone();
        children.sort_by(|&a, &b| self.nodes[b].size.cmp(&self.nodes[a].size));
        children
    }

    pub fn set_scan_state(&mut self, index: usize, state: ScanState) {
        self.nodes[index].scan_state = state;
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn file_count(&self) -> usize {
        self.nodes
            .iter()
            .filter(|n| n.kind == NodeKind::File)
            .count()
    }

    /// Find or create a child directory by name, returning its index.
    pub fn find_or_create_child_dir(&mut self, parent: usize, name: OsString) -> usize {
        // Check if child already exists
        for &child in &self.nodes[parent].children {
            if self.nodes[child].name == name && self.nodes[child].kind == NodeKind::Directory {
                return child;
            }
        }
        self.add_child(parent, name, NodeKind::Directory, 0)
    }

    /// Total size at given node.
    pub fn total_size(&self) -> u64 {
        self.nodes[self.root].size
    }

    /// Iterator over children indices of a node.
    pub fn children(&self, index: usize) -> &[usize] {
        &self.nodes[index].children
    }
}
```

- [ ] **Step 4: Add module declaration to main.rs**

Write `src/main.rs`:

```rust
pub mod tree;

fn main() {
    println!("tuidiskstat");
}
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test --test tree_tests`
Expected: all 8 tests pass

- [ ] **Step 6: Commit**

```bash
git add src/tree.rs src/main.rs tests/tree_tests.rs
git commit -m "feat: add arena-based file tree with tests"
```

---

### Task 3: Platform-Specific Skip Rules

**Files:**
- Create: `src/platform.rs`
- Create: `tests/platform_tests.rs`
- Modify: `src/main.rs` (add module declaration)

- [ ] **Step 1: Write failing tests**

Write `tests/platform_tests.rs`:

```rust
use std::path::Path;
use tuidiskstat::platform::{should_skip, should_exclude_from_size};

#[test]
fn test_skip_proc() {
    // /proc should be skipped on Linux
    if cfg!(target_os = "linux") {
        assert!(should_skip(Path::new("/proc")));
        assert!(should_skip(Path::new("/sys")));
    }
}

#[test]
fn test_dont_skip_normal_dirs() {
    assert!(!should_skip(Path::new("/home/user/documents")));
    assert!(!should_skip(Path::new("/tmp/mydir")));
}

#[test]
fn test_exclude_ds_store_from_size() {
    if cfg!(target_os = "macos") {
        assert!(should_exclude_from_size(Path::new("/some/dir/.DS_Store")));
    }
}

#[test]
fn test_dont_exclude_normal_files() {
    assert!(!should_exclude_from_size(Path::new("/some/dir/file.txt")));
}

#[test]
fn test_glob_exclude_patterns() {
    use tuidiskstat::platform::matches_exclude_pattern;

    assert!(matches_exclude_pattern(
        Path::new("/home/user/node_modules"),
        &["node_modules".to_string()]
    ));
    assert!(!matches_exclude_pattern(
        Path::new("/home/user/src"),
        &["node_modules".to_string()]
    ));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test platform_tests 2>&1 | head -10`
Expected: compilation error — module `platform` not found

- [ ] **Step 3: Implement platform.rs**

Write `src/platform.rs`:

```rust
use std::path::Path;

/// Returns true if this path should be skipped entirely during scanning.
pub fn should_skip(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        let p = path.to_string_lossy();
        if p == "/proc" || p.starts_with("/proc/")
            || p == "/sys" || p.starts_with("/sys/")
            || p == "/dev" || p.starts_with("/dev/")
        {
            return true;
        }
    }

    #[cfg(target_os = "windows")]
    {
        // Skip system volume information and recycle bin
        if let Some(name) = path.file_name() {
            let name_lower = name.to_string_lossy().to_lowercase();
            if name_lower == "system volume information" || name_lower == "$recycle.bin" {
                return true;
            }
        }
    }

    false
}

/// Returns true if this file should be excluded from size calculations.
pub fn should_exclude_from_size(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        if let Some(name) = path.file_name() {
            if name == ".DS_Store" {
                return true;
            }
        }
    }

    // Suppress unused variable warning on non-macOS
    let _ = path;
    false
}

/// Returns true if the path matches any of the user-provided exclude patterns.
pub fn matches_exclude_pattern(path: &Path, patterns: &[String]) -> bool {
    if let Some(name) = path.file_name() {
        let name_str = name.to_string_lossy();
        for pattern in patterns {
            if let Ok(pat) = glob::Pattern::new(pattern) {
                if pat.matches(&name_str) {
                    return true;
                }
            }
            // Also match if pattern equals the file/dir name exactly
            if name_str == *pattern {
                return true;
            }
        }
    }
    false
}

/// Open a path in the system's default application.
pub fn open_in_default(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn()?;
    }
    Ok(())
}
```

- [ ] **Step 4: Add module to main.rs**

Modify `src/main.rs` — add `pub mod platform;` after the `tree` module.

```rust
pub mod tree;
pub mod platform;

fn main() {
    println!("tuidiskstat");
}
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test --test platform_tests`
Expected: all tests pass

- [ ] **Step 6: Commit**

```bash
git add src/platform.rs src/main.rs tests/platform_tests.rs
git commit -m "feat: add platform-specific skip rules and open helpers"
```

---

### Task 4: Scanner (jwalk + crossbeam channel)

**Files:**
- Create: `src/scanner.rs`
- Create: `tests/scanner_tests.rs`
- Modify: `src/main.rs` (add module declaration)

- [ ] **Step 1: Write failing tests**

Write `tests/scanner_tests.rs`:

```rust
use std::fs;
use tempfile::TempDir;
use tuidiskstat::scanner::{spawn_scanner, ScanEntry, ScanMessage};

#[test]
fn test_scanner_finds_files() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::write(root.join("file1.txt"), "hello").unwrap();
    fs::write(root.join("file2.txt"), "world!").unwrap();
    fs::create_dir(root.join("subdir")).unwrap();
    fs::write(root.join("subdir/nested.txt"), "nested content").unwrap();

    let rx = spawn_scanner(root.to_path_buf(), vec![], None);

    let mut entries = Vec::new();
    for msg in rx {
        match msg {
            ScanMessage::Entry(e) => entries.push(e),
            ScanMessage::Done => break,
            ScanMessage::Error(_) => {}
        }
    }

    // Should find at least 3 files and 1 subdirectory
    let file_entries: Vec<_> = entries.iter().filter(|e| !e.is_dir).collect();
    let dir_entries: Vec<_> = entries.iter().filter(|e| e.is_dir).collect();

    assert!(file_entries.len() >= 3, "Expected at least 3 files, got {}", file_entries.len());
    assert!(dir_entries.len() >= 1, "Expected at least 1 dir, got {}", dir_entries.len());

    // Check that sizes are reported
    let file1: Vec<_> = entries
        .iter()
        .filter(|e| e.path.file_name().map(|n| n == "file1.txt").unwrap_or(false))
        .collect();
    assert_eq!(file1.len(), 1);
    assert_eq!(file1[0].size, 5); // "hello" = 5 bytes
}

#[test]
fn test_scanner_respects_exclude() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::create_dir(root.join("node_modules")).unwrap();
    fs::write(root.join("node_modules/pkg.json"), "{}").unwrap();
    fs::write(root.join("keep.txt"), "keep").unwrap();

    let rx = spawn_scanner(
        root.to_path_buf(),
        vec!["node_modules".to_string()],
        None,
    );

    let mut entries = Vec::new();
    for msg in rx {
        match msg {
            ScanMessage::Entry(e) => entries.push(e),
            ScanMessage::Done => break,
            ScanMessage::Error(_) => {}
        }
    }

    // Should not find anything inside node_modules
    let nm_entries: Vec<_> = entries
        .iter()
        .filter(|e| e.path.to_string_lossy().contains("node_modules"))
        .collect();
    assert!(nm_entries.is_empty(), "node_modules should be excluded");

    // Should still find keep.txt
    let keep: Vec<_> = entries
        .iter()
        .filter(|e| e.path.file_name().map(|n| n == "keep.txt").unwrap_or(false))
        .collect();
    assert_eq!(keep.len(), 1);
}

#[test]
fn test_scanner_sends_done() {
    let tmp = TempDir::new().unwrap();
    let rx = spawn_scanner(tmp.path().to_path_buf(), vec![], None);

    let mut got_done = false;
    for msg in rx {
        if matches!(msg, ScanMessage::Done) {
            got_done = true;
            break;
        }
    }
    assert!(got_done, "Scanner should send Done when finished");
}

#[test]
fn test_scanner_max_depth() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::create_dir_all(root.join("a/b/c")).unwrap();
    fs::write(root.join("a/b/c/deep.txt"), "deep").unwrap();
    fs::write(root.join("a/shallow.txt"), "shallow").unwrap();

    let rx = spawn_scanner(root.to_path_buf(), vec![], Some(2));

    let mut entries = Vec::new();
    for msg in rx {
        match msg {
            ScanMessage::Entry(e) => entries.push(e),
            ScanMessage::Done => break,
            ScanMessage::Error(_) => {}
        }
    }

    // At depth 2, we should see "a" (depth 1), "b" (depth 2), "shallow.txt" (depth 2)
    // but NOT "c" (depth 3) or "deep.txt" (depth 4)
    let deep: Vec<_> = entries
        .iter()
        .filter(|e| e.path.file_name().map(|n| n == "deep.txt").unwrap_or(false))
        .collect();
    assert!(deep.is_empty(), "deep.txt at depth 4 should be excluded by max_depth=2");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test scanner_tests 2>&1 | head -10`
Expected: compilation error — module `scanner` not found

- [ ] **Step 3: Implement scanner.rs**

Write `src/scanner.rs`:

```rust
use crate::platform;
use crossbeam_channel::{Receiver, Sender};
use jwalk::WalkDir;
use std::path::PathBuf;
use std::thread;

#[derive(Debug)]
pub struct ScanEntry {
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub depth: usize,
}

#[derive(Debug)]
pub enum ScanMessage {
    Entry(ScanEntry),
    Error(String),
    Done,
}

/// Spawn a background scanner thread. Returns a receiver for scan messages.
/// `exclude_patterns`: glob patterns for directories/files to skip.
/// `max_depth`: optional limit on directory traversal depth.
pub fn spawn_scanner(
    root: PathBuf,
    exclude_patterns: Vec<String>,
    max_depth: Option<usize>,
) -> Receiver<ScanMessage> {
    let (tx, rx) = crossbeam_channel::unbounded::<ScanMessage>();

    thread::spawn(move || {
        scan_directory(root, &exclude_patterns, max_depth, &tx);
        let _ = tx.send(ScanMessage::Done);
    });

    rx
}

fn scan_directory(
    root: PathBuf,
    exclude_patterns: &[String],
    max_depth: Option<usize>,
    tx: &Sender<ScanMessage>,
) {
    let mut walker = WalkDir::new(&root)
        .skip_hidden(false)
        .follow_links(false)
        .sort(false); // No sorting for speed

    if let Some(depth) = max_depth {
        walker = walker.max_depth(depth);
    }

    for entry in walker {
        match entry {
            Ok(entry) => {
                let path = entry.path();

                // Skip the root itself
                if path == root {
                    continue;
                }

                // Platform-specific skips
                if platform::should_skip(&path) {
                    continue;
                }

                // User exclude patterns
                if platform::matches_exclude_pattern(&path, exclude_patterns) {
                    continue;
                }

                let is_dir = entry.file_type().is_dir();
                let is_symlink = entry.file_type().is_symlink();

                let size = if is_dir || is_symlink {
                    0
                } else if platform::should_exclude_from_size(&path) {
                    0
                } else {
                    entry.metadata().map(|m| m.len()).unwrap_or(0)
                };

                let scan_entry = ScanEntry {
                    path,
                    size,
                    is_dir,
                    is_symlink,
                    depth: entry.depth(),
                };

                if tx.send(ScanMessage::Entry(scan_entry)).is_err() {
                    return; // Receiver dropped, stop scanning
                }
            }
            Err(e) => {
                let _ = tx.send(ScanMessage::Error(e.to_string()));
            }
        }
    }
}
```

- [ ] **Step 4: Add module to main.rs**

```rust
pub mod tree;
pub mod platform;
pub mod scanner;

fn main() {
    println!("tuidiskstat");
}
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test --test scanner_tests`
Expected: all 4 tests pass

- [ ] **Step 6: Commit**

```bash
git add src/scanner.rs src/main.rs tests/scanner_tests.rs
git commit -m "feat: add parallel scanner with jwalk and crossbeam channel"
```

---

### Task 5: Squarified Treemap Layout Algorithm

**Files:**
- Create: `src/treemap.rs`
- Create: `tests/treemap_tests.rs`
- Modify: `src/main.rs` (add module declaration)

- [ ] **Step 1: Write failing tests**

Write `tests/treemap_tests.rs`:

```rust
use tuidiskstat::treemap::{squarify, LayoutRect};

#[test]
fn test_single_item() {
    let sizes = vec![(0usize, 1000u64)]; // (node_index, size)
    let rects = squarify(&sizes, 0.0, 0.0, 80.0, 40.0);

    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].node_index, 0);
    assert!((rects[0].x - 0.0).abs() < 0.01);
    assert!((rects[0].y - 0.0).abs() < 0.01);
    assert!((rects[0].w - 80.0).abs() < 0.01);
    assert!((rects[0].h - 40.0).abs() < 0.01);
}

#[test]
fn test_two_equal_items() {
    let sizes = vec![(0, 500), (1, 500)];
    let rects = squarify(&sizes, 0.0, 0.0, 80.0, 40.0);

    assert_eq!(rects.len(), 2);

    // Total area should be preserved
    let total_area: f64 = rects.iter().map(|r| r.w * r.h).sum();
    assert!((total_area - 80.0 * 40.0).abs() < 1.0);

    // Each should get half the area
    for r in &rects {
        let area = r.w * r.h;
        assert!((area - 1600.0).abs() < 1.0); // 80*40/2 = 1600
    }
}

#[test]
fn test_proportional_areas() {
    let sizes = vec![(0, 750), (1, 250)];
    let rects = squarify(&sizes, 0.0, 0.0, 100.0, 100.0);

    assert_eq!(rects.len(), 2);

    let area_0 = rects[0].w * rects[0].h;
    let area_1 = rects[1].w * rects[1].h;

    // First item should have ~75% of total area (10000)
    assert!((area_0 - 7500.0).abs() < 100.0);
    assert!((area_1 - 2500.0).abs() < 100.0);
}

#[test]
fn test_empty_input() {
    let sizes: Vec<(usize, u64)> = vec![];
    let rects = squarify(&sizes, 0.0, 0.0, 80.0, 40.0);
    assert!(rects.is_empty());
}

#[test]
fn test_no_overlap() {
    let sizes = vec![(0, 400), (1, 300), (2, 200), (3, 100)];
    let rects = squarify(&sizes, 0.0, 0.0, 100.0, 100.0);

    assert_eq!(rects.len(), 4);

    // No rectangle should overlap another
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            let a = &rects[i];
            let b = &rects[j];
            let overlap_x = a.x < b.x + b.w && a.x + a.w > b.x;
            let overlap_y = a.y < b.y + b.h && a.y + a.h > b.y;
            assert!(
                !(overlap_x && overlap_y),
                "Rectangles {} and {} overlap: {:?} vs {:?}",
                i,
                j,
                a,
                b
            );
        }
    }
}

#[test]
fn test_rects_within_bounds() {
    let sizes = vec![(0, 500), (1, 300), (2, 200), (3, 150), (4, 50)];
    let rects = squarify(&sizes, 10.0, 20.0, 60.0, 30.0);

    for r in &rects {
        assert!(r.x >= 10.0 - 0.01, "x={} out of bounds", r.x);
        assert!(r.y >= 20.0 - 0.01, "y={} out of bounds", r.y);
        assert!(
            r.x + r.w <= 70.0 + 0.01,
            "right edge {} out of bounds",
            r.x + r.w
        );
        assert!(
            r.y + r.h <= 50.0 + 0.01,
            "bottom edge {} out of bounds",
            r.y + r.h
        );
    }
}

#[test]
fn test_aspect_ratios_reasonable() {
    // Squarified treemap should produce decent aspect ratios
    let sizes = vec![(0, 600), (1, 600), (2, 400), (3, 400)];
    let rects = squarify(&sizes, 0.0, 0.0, 100.0, 100.0);

    for r in &rects {
        let aspect = if r.w > r.h { r.w / r.h } else { r.h / r.w };
        assert!(
            aspect < 5.0,
            "Aspect ratio {} too extreme for rect {:?}",
            aspect,
            r
        );
    }
}

#[test]
fn test_zero_size_items_excluded() {
    let sizes = vec![(0, 500), (1, 0), (2, 300)];
    let rects = squarify(&sizes, 0.0, 0.0, 100.0, 100.0);

    // Zero-size items should not produce rects
    let indices: Vec<usize> = rects.iter().map(|r| r.node_index).collect();
    assert!(!indices.contains(&1), "Zero-size item should not get a rect");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test treemap_tests 2>&1 | head -10`
Expected: compilation error — module `treemap` not found

- [ ] **Step 3: Implement treemap.rs**

Write `src/treemap.rs`:

```rust
/// A positioned rectangle in the treemap layout.
#[derive(Debug, Clone)]
pub struct LayoutRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub node_index: usize,
}

/// Compute a squarified treemap layout.
///
/// `items`: slice of (node_index, size) — must be pre-sorted descending by size (or will be sorted).
/// `x, y, w, h`: bounding rectangle for the layout.
///
/// Returns a flat list of `LayoutRect` for each item with size > 0.
pub fn squarify(items: &[(usize, u64)], x: f64, y: f64, w: f64, h: f64) -> Vec<LayoutRect> {
    // Filter out zero-size items and sort descending
    let mut sized: Vec<(usize, u64)> = items.iter().copied().filter(|&(_, s)| s > 0).collect();
    sized.sort_by(|a, b| b.1.cmp(&a.1));

    if sized.is_empty() || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }

    let total_size: f64 = sized.iter().map(|&(_, s)| s as f64).sum();
    let total_area = w * h;

    // Convert sizes to areas proportional to the bounding rect
    let areas: Vec<f64> = sized
        .iter()
        .map(|&(_, s)| (s as f64 / total_size) * total_area)
        .collect();

    let mut result = Vec::with_capacity(sized.len());
    squarify_recursive(&sized, &areas, x, y, w, h, &mut result);
    result
}

fn squarify_recursive(
    items: &[(usize, u64)],
    areas: &[f64],
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    result: &mut Vec<LayoutRect>,
) {
    if items.is_empty() || w <= 0.0 || h <= 0.0 {
        return;
    }

    if items.len() == 1 {
        result.push(LayoutRect {
            x,
            y,
            w,
            h,
            node_index: items[0].0,
        });
        return;
    }

    // Determine the short side of the remaining rectangle
    let short_side = w.min(h);

    // Find the best split: add items to the current row until aspect ratio worsens
    let mut row: Vec<usize> = Vec::new(); // indices into items/areas
    let mut row_area = 0.0;
    let mut best_worst_ratio = f64::MAX;

    for i in 0..items.len() {
        row.push(i);
        row_area += areas[i];

        let worst = worst_aspect_ratio(&row, areas, row_area, short_side);

        if worst > best_worst_ratio && row.len() > 1 {
            // Adding this item made it worse — remove it and lay out what we have
            row.pop();
            row_area -= areas[i];
            break;
        }

        best_worst_ratio = worst;

        // If this is the last item, the row is everything
        if i == items.len() - 1 {
            // Include all remaining items
        }
    }

    // Lay out the row
    let row_len = row.len();
    let row_total_area: f64 = row.iter().map(|&i| areas[i]).sum();

    if w >= h {
        // Lay out vertically on the left side
        let row_width = row_total_area / h;
        let mut cy = y;
        for &i in &row {
            let item_h = areas[i] / row_width;
            result.push(LayoutRect {
                x,
                y: cy,
                w: row_width,
                h: item_h,
                node_index: items[i].0,
            });
            cy += item_h;
        }
        // Recurse on remaining rectangle
        squarify_recursive(
            &items[row_len..],
            &areas[row_len..],
            x + row_width,
            y,
            w - row_width,
            h,
            result,
        );
    } else {
        // Lay out horizontally on the top
        let row_height = row_total_area / w;
        let mut cx = x;
        for &i in &row {
            let item_w = areas[i] / row_height;
            result.push(LayoutRect {
                x: cx,
                y,
                w: item_w,
                h: row_height,
                node_index: items[i].0,
            });
            cx += item_w;
        }
        // Recurse on remaining rectangle
        squarify_recursive(
            &items[row_len..],
            &areas[row_len..],
            x,
            y + row_height,
            w,
            h - row_height,
            result,
        );
    }
}

/// Compute the worst (highest) aspect ratio of rectangles in the current row.
fn worst_aspect_ratio(
    row: &[usize],
    areas: &[f64],
    row_area: f64,
    short_side: f64,
) -> f64 {
    if row.is_empty() || row_area <= 0.0 || short_side <= 0.0 {
        return f64::MAX;
    }

    let s2 = short_side * short_side;
    let mut worst = 0.0f64;

    for &i in row {
        let a = areas[i];
        if a <= 0.0 {
            continue;
        }
        // aspect ratio = max(w*s^2 / r^2, r^2 / (w*s^2))
        // where w = area of this item, r = total row area, s = short side
        let ratio1 = (row_area * row_area) / (s2 * a);
        let ratio2 = (s2 * a) / (row_area * row_area);
        let ratio = ratio1.max(ratio2);
        worst = worst.max(ratio);
    }

    worst
}
```

- [ ] **Step 4: Add module to main.rs**

```rust
pub mod tree;
pub mod platform;
pub mod scanner;
pub mod treemap;

fn main() {
    println!("tuidiskstat");
}
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test --test treemap_tests`
Expected: all 8 tests pass

- [ ] **Step 6: Commit**

```bash
git add src/treemap.rs src/main.rs tests/treemap_tests.rs
git commit -m "feat: add squarified treemap layout algorithm with tests"
```

---

### Task 6: App State & Event Loop Shell

**Files:**
- Create: `src/app.rs`
- Create: `src/input.rs`
- Modify: `src/main.rs` (full rewrite with clap + terminal setup)

- [ ] **Step 1: Implement app.rs — the core app state and event loop**

Write `src/app.rs`:

```rust
use crate::scanner::{ScanMessage, spawn_scanner};
use crate::tree::{FileTree, NodeKind, ScanState};
use crate::treemap::{squarify, LayoutRect};
use crossbeam_channel::Receiver;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub enum AppMode {
    Normal,
    Command(String),
    Search(String),
    Confirm(ConfirmAction),
    Help,
    Detail,
}

pub enum ConfirmAction {
    TrashItems(Vec<usize>),
    PermanentDelete(Vec<usize>, String), // nodes, typed confirmation text
    MoveItems(Vec<usize>, String),       // nodes, target path
}

pub struct App {
    pub tree: FileTree,
    pub root_path: PathBuf,
    pub layout_rects: Vec<LayoutRect>,
    pub selected: usize,          // index into layout_rects
    pub zoom_stack: Vec<usize>,   // stack of node indices (for zoom out)
    pub current_root: usize,      // which tree node is the current treemap root
    pub mode: AppMode,
    pub show_tree_panel: bool,
    pub tree_panel_selected: usize, // node index selected in tree panel
    pub marked: Vec<usize>,       // node indices marked for batch operations
    pub scan_rx: Option<Receiver<ScanMessage>>,
    pub scanning: bool,
    pub scan_file_count: usize,
    pub scan_total_size: u64,
    pub status_message: Option<String>,
    pub should_quit: bool,
    pub exclude_patterns: Vec<String>,
    pub no_trash: bool,
    last_layout_time: Instant,
    layout_dirty: bool,
    // Map from path to node index for efficient tree building
    path_to_node: std::collections::HashMap<PathBuf, usize>,
}

impl App {
    pub fn new(root_path: PathBuf, exclude_patterns: Vec<String>, max_depth: Option<usize>, no_trash: bool) -> Self {
        let tree = FileTree::new(root_path.clone());
        let root = tree.root();
        let mut path_to_node = std::collections::HashMap::new();
        path_to_node.insert(root_path.clone(), root);

        let scan_rx = Some(spawn_scanner(
            root_path.clone(),
            exclude_patterns.clone(),
            max_depth,
        ));

        App {
            tree,
            root_path,
            layout_rects: Vec::new(),
            selected: 0,
            zoom_stack: Vec::new(),
            current_root: root,
            mode: AppMode::Normal,
            show_tree_panel: false,
            tree_panel_selected: root,
            marked: Vec::new(),
            scan_rx: Some(scan_rx.unwrap()),
            scanning: true,
            scan_file_count: 0,
            scan_total_size: 0,
            status_message: None,
            should_quit: false,
            exclude_patterns,
            no_trash,
            last_layout_time: Instant::now(),
            layout_dirty: true,
            path_to_node,
        }
    }

    /// Drain pending scan entries from the channel. Call this each tick.
    pub fn process_scan_messages(&mut self) {
        let rx = match &self.scan_rx {
            Some(rx) => rx,
            None => return,
        };

        let mut count = 0;
        let batch_limit = 1000;

        loop {
            match rx.try_recv() {
                Ok(ScanMessage::Entry(entry)) => {
                    // Find or create parent node
                    let parent_path = match entry.path.parent() {
                        Some(p) => p.to_path_buf(),
                        None => continue,
                    };

                    let parent_idx = self.ensure_parent_node(&parent_path);

                    let name = entry
                        .path
                        .file_name()
                        .map(|n| n.to_os_string())
                        .unwrap_or_else(|| OsString::from("?"));

                    let kind = if entry.is_dir {
                        NodeKind::Directory
                    } else if entry.is_symlink {
                        NodeKind::Symlink
                    } else {
                        NodeKind::File
                    };

                    let idx = self.tree.add_child(parent_idx, name, kind, entry.size);
                    self.path_to_node.insert(entry.path, idx);

                    if !entry.is_dir {
                        self.scan_file_count += 1;
                        self.scan_total_size += entry.size;
                    }

                    self.layout_dirty = true;
                    count += 1;
                    if count >= batch_limit {
                        break;
                    }
                }
                Ok(ScanMessage::Error(_)) => {
                    count += 1;
                    if count >= batch_limit {
                        break;
                    }
                }
                Ok(ScanMessage::Done) => {
                    self.scanning = false;
                    self.scan_rx = None;
                    self.tree.propagate_sizes();
                    self.tree.set_scan_state(self.tree.root(), ScanState::Complete);
                    self.layout_dirty = true;
                    break;
                }
                Err(_) => break, // Channel empty or disconnected
            }
        }

        // Propagate sizes periodically during scan
        if count > 0 {
            self.tree.propagate_sizes();
        }
    }

    fn ensure_parent_node(&mut self, parent_path: &PathBuf) -> usize {
        if let Some(&idx) = self.path_to_node.get(parent_path) {
            return idx;
        }

        // Build parent chain
        let grandparent_path = parent_path.parent().unwrap().to_path_buf();
        let grandparent_idx = self.ensure_parent_node(&grandparent_path);

        let name = parent_path
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| OsString::from("?"));

        let idx = self.tree.find_or_create_child_dir(grandparent_idx, name);
        self.path_to_node.insert(parent_path.clone(), idx);
        idx
    }

    /// Recompute treemap layout if needed (throttled to 200ms during scan).
    pub fn update_layout(&mut self, width: f64, height: f64) {
        let throttle = Duration::from_millis(200);
        let now = Instant::now();

        if !self.layout_dirty {
            return;
        }

        if self.scanning && now.duration_since(self.last_layout_time) < throttle {
            return;
        }

        let items: Vec<(usize, u64)> = self
            .tree
            .children_sorted_by_size(self.current_root)
            .iter()
            .map(|&idx| (idx, self.tree.node(idx).size))
            .collect();

        self.layout_rects = squarify(&items, 0.0, 0.0, width, height);
        self.last_layout_time = now;
        self.layout_dirty = false;

        // Clamp selection
        if self.selected >= self.layout_rects.len() && !self.layout_rects.is_empty() {
            self.selected = 0;
        }
    }

    /// Get the node index of the currently highlighted treemap rect.
    pub fn selected_node(&self) -> Option<usize> {
        self.layout_rects.get(self.selected).map(|r| r.node_index)
    }

    /// Zoom into a directory.
    pub fn zoom_in(&mut self) {
        if let Some(node_idx) = self.selected_node() {
            if self.tree.node(node_idx).kind == NodeKind::Directory {
                self.zoom_stack.push(self.current_root);
                self.current_root = node_idx;
                self.selected = 0;
                self.layout_dirty = true;
            }
        }
    }

    /// Zoom out one level.
    pub fn zoom_out(&mut self) {
        if let Some(prev) = self.zoom_stack.pop() {
            self.current_root = prev;
            self.selected = 0;
            self.layout_dirty = true;
        }
    }

    /// Zoom to a specific breadcrumb index (0 = root).
    pub fn zoom_to_breadcrumb(&mut self, index: usize) {
        if index == 0 {
            self.current_root = self.tree.root();
            self.zoom_stack.clear();
            self.selected = 0;
            self.layout_dirty = true;
        } else if index <= self.zoom_stack.len() {
            // Pop down to that level
            let target = if index < self.zoom_stack.len() {
                self.zoom_stack[index]
            } else {
                self.current_root
            };
            self.zoom_stack.truncate(index);
            self.current_root = target;
            self.selected = 0;
            self.layout_dirty = true;
        }
    }

    /// Get the breadcrumb path segments for the current zoom level.
    pub fn breadcrumbs(&self) -> Vec<(usize, String)> {
        let mut crumbs = Vec::new();
        // Root
        crumbs.push((
            self.tree.root(),
            self.root_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| self.root_path.to_string_lossy().to_string()),
        ));
        for &node_idx in &self.zoom_stack {
            if node_idx != self.tree.root() {
                crumbs.push((
                    node_idx,
                    self.tree.node(node_idx).name.to_string_lossy().to_string(),
                ));
            }
        }
        if self.current_root != self.tree.root()
            && !self.zoom_stack.contains(&self.current_root)
        {
            crumbs.push((
                self.current_root,
                self.tree
                    .node(self.current_root)
                    .name
                    .to_string_lossy()
                    .to_string(),
            ));
        }
        crumbs
    }

    /// Toggle mark on the selected item.
    pub fn toggle_mark(&mut self) {
        if let Some(node_idx) = self.selected_node() {
            if let Some(pos) = self.marked.iter().position(|&n| n == node_idx) {
                self.marked.remove(pos);
            } else {
                self.marked.push(node_idx);
            }
        }
    }

    /// Get the list of nodes to act on (marked items, or the selected item).
    pub fn action_targets(&self) -> Vec<usize> {
        if self.marked.is_empty() {
            self.selected_node().into_iter().collect()
        } else {
            self.marked.clone()
        }
    }

    /// Move selection in the treemap (spatial navigation).
    pub fn move_selection(&mut self, dx: i32, dy: i32) {
        if self.layout_rects.is_empty() {
            return;
        }

        let current = &self.layout_rects[self.selected];
        let cx = current.x + current.w / 2.0;
        let cy = current.y + current.h / 2.0;

        let mut best_idx = self.selected;
        let mut best_dist = f64::MAX;

        for (i, rect) in self.layout_rects.iter().enumerate() {
            if i == self.selected {
                continue;
            }

            let rx = rect.x + rect.w / 2.0;
            let ry = rect.y + rect.h / 2.0;

            let ddx = rx - cx;
            let ddy = ry - cy;

            // Check direction
            let in_direction = match (dx, dy) {
                (1, 0) => ddx > 0.1,   // right
                (-1, 0) => ddx < -0.1, // left
                (0, 1) => ddy > 0.1,   // down
                (0, -1) => ddy < -0.1, // up
                _ => false,
            };

            if !in_direction {
                continue;
            }

            let dist = ddx * ddx + ddy * ddy;
            if dist < best_dist {
                best_dist = dist;
                best_idx = i;
            }
        }

        self.selected = best_idx;
    }

    pub fn force_layout_update(&mut self) {
        self.layout_dirty = true;
        self.last_layout_time = Instant::now() - Duration::from_secs(1);
    }
}
```

- [ ] **Step 2: Implement input.rs — key mapping**

Write `src/input.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Quit,
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    ZoomIn,
    ZoomOut,
    ToggleTreePanel,
    ToggleMark,
    Delete,
    PermanentDelete,
    Move,
    Open,
    YankPath,
    OpenCommand,
    OpenSearch,
    ShowHelp,
    ShowDetail,
    BreadcrumbJump(usize),
    Rescan,
    Confirm,
    Cancel,
    Backspace,
    TypeChar(char),
    None,
}

pub fn key_to_action(key: KeyEvent, in_command_mode: bool) -> Action {
    if in_command_mode {
        return match key.code {
            KeyCode::Esc => Action::Cancel,
            KeyCode::Enter => Action::Confirm,
            KeyCode::Backspace => Action::Backspace,
            KeyCode::Char(c) => Action::TypeChar(c),
            _ => Action::None,
        };
    }

    match key.code {
        KeyCode::Char('q') => Action::Quit,
        KeyCode::Char('k') | KeyCode::Up => Action::MoveUp,
        KeyCode::Char('j') | KeyCode::Down => Action::MoveDown,
        KeyCode::Char('h') | KeyCode::Left => Action::MoveLeft,
        KeyCode::Char('l') | KeyCode::Right => Action::MoveRight,
        KeyCode::Enter => Action::ZoomIn,
        KeyCode::Backspace | KeyCode::Char('u') => Action::ZoomOut,
        KeyCode::Tab => Action::ToggleTreePanel,
        KeyCode::Char(' ') => Action::ToggleMark,
        KeyCode::Char('d') => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Action::PermanentDelete
            } else {
                Action::Delete
            }
        }
        KeyCode::Char('D') => Action::PermanentDelete,
        KeyCode::Char('m') => Action::Move,
        KeyCode::Char('o') => Action::Open,
        KeyCode::Char('y') => Action::YankPath,
        KeyCode::Char(':') => Action::OpenCommand,
        KeyCode::Char('/') => Action::OpenSearch,
        KeyCode::Char('?') => Action::ShowHelp,
        KeyCode::Char('i') => Action::ShowDetail,
        KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
            Action::BreadcrumbJump(c.to_digit(10).unwrap() as usize)
        }
        KeyCode::Esc => Action::Cancel,
        _ => Action::None,
    }
}
```

- [ ] **Step 3: Rewrite main.rs with clap, terminal setup, and event loop**

Write `src/main.rs`:

```rust
pub mod app;
pub mod input;
pub mod operations;
pub mod platform;
pub mod scanner;
pub mod tree;
pub mod treemap;
pub mod ui;

use app::{App, AppMode, ConfirmAction};
use clap::Parser;
use crossterm::{
    event::{self, Event, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use input::{key_to_action, Action};
use ratatui::prelude::*;
use std::io::stdout;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "tuidiskstat", about = "TUI disk usage analyzer with treemap visualization")]
struct Cli {
    /// Directory to scan (defaults to current directory)
    #[arg(default_value = ".")]
    path: PathBuf,

    /// Limit scan depth
    #[arg(short = 'd', long)]
    max_depth: Option<usize>,

    /// Always permanently delete (skip trash)
    #[arg(long)]
    no_trash: bool,

    /// Glob patterns to exclude from scan
    #[arg(long, num_args = 1..)]
    exclude: Vec<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    let path = cli.path.canonicalize().unwrap_or(cli.path);

    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout());
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(path, cli.exclude, cli.max_depth, cli.no_trash);

    let result = run_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;

    result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    app: &mut App,
) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        if app.should_quit {
            return Ok(());
        }

        // Process scan messages
        app.process_scan_messages();

        // Render
        terminal.draw(|frame| {
            let area = frame.area();
            let treemap_height = (area.height.saturating_sub(2)) as f64 * 2.0; // half-block doubles vertical res
            let treemap_width = if app.show_tree_panel {
                (area.width as f64 * 0.7).floor()
            } else {
                area.width as f64
            };

            app.update_layout(treemap_width, treemap_height);
            ui::draw(frame, app);
        })?;

        // Poll for events with a timeout to keep processing scan messages
        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                let in_command = matches!(
                    app.mode,
                    AppMode::Command(_) | AppMode::Search(_) | AppMode::Confirm(_)
                );
                let action = key_to_action(key, in_command);

                handle_action(app, action);
            }
        }
    }
}

fn handle_action(app: &mut App, action: Action) {
    match &app.mode {
        AppMode::Normal => handle_normal_action(app, action),
        AppMode::Command(_) => handle_command_action(app, action),
        AppMode::Search(_) => handle_search_action(app, action),
        AppMode::Confirm(_) => handle_confirm_action(app, action),
        AppMode::Help => {
            if matches!(action, Action::Quit | Action::Cancel | Action::ShowHelp) {
                app.mode = AppMode::Normal;
            }
        }
        AppMode::Detail => {
            if matches!(action, Action::Cancel | Action::ShowDetail | Action::Quit) {
                app.mode = AppMode::Normal;
            }
        }
    }
}

fn handle_normal_action(app: &mut App, action: Action) {
    match action {
        Action::Quit => app.should_quit = true,
        Action::MoveUp => app.move_selection(0, -1),
        Action::MoveDown => app.move_selection(0, 1),
        Action::MoveLeft => app.move_selection(-1, 0),
        Action::MoveRight => app.move_selection(1, 0),
        Action::ZoomIn => app.zoom_in(),
        Action::ZoomOut => app.zoom_out(),
        Action::ToggleTreePanel => app.show_tree_panel = !app.show_tree_panel,
        Action::ToggleMark => app.toggle_mark(),
        Action::Delete => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::TrashItems(targets));
            }
        }
        Action::PermanentDelete => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::PermanentDelete(targets, String::new()));
            }
        }
        Action::Move => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::MoveItems(targets, String::new()));
            }
        }
        Action::Open => {
            if let Some(idx) = app.selected_node() {
                let path = app.tree.full_path(idx);
                let _ = crate::platform::open_in_default(&path);
            }
        }
        Action::YankPath => {
            if let Some(idx) = app.selected_node() {
                let path = app.tree.full_path(idx);
                crate::operations::copy_path_to_clipboard(&path);
                app.status_message = Some("Path copied to clipboard".to_string());
            }
        }
        Action::OpenCommand => app.mode = AppMode::Command(String::new()),
        Action::OpenSearch => app.mode = AppMode::Search(String::new()),
        Action::ShowHelp => app.mode = AppMode::Help,
        Action::ShowDetail => app.mode = AppMode::Detail,
        Action::BreadcrumbJump(n) => app.zoom_to_breadcrumb(n),
        _ => {}
    }
}

fn handle_command_action(app: &mut App, action: Action) {
    match action {
        Action::Cancel => app.mode = AppMode::Normal,
        Action::TypeChar(c) => {
            if let AppMode::Command(ref mut s) = app.mode {
                s.push(c);
            }
        }
        Action::Backspace => {
            if let AppMode::Command(ref mut s) = app.mode {
                s.pop();
            }
        }
        Action::Confirm => {
            let cmd = if let AppMode::Command(ref s) = app.mode {
                s.clone()
            } else {
                String::new()
            };
            app.mode = AppMode::Normal;
            execute_command(app, &cmd);
        }
        _ => {}
    }
}

fn handle_search_action(app: &mut App, action: Action) {
    match action {
        Action::Cancel => app.mode = AppMode::Normal,
        Action::TypeChar(c) => {
            if let AppMode::Search(ref mut s) = app.mode {
                s.push(c);
            }
            // Live filter could be added here
        }
        Action::Backspace => {
            if let AppMode::Search(ref mut s) = app.mode {
                s.pop();
            }
        }
        Action::Confirm => {
            // Apply the search filter
            app.mode = AppMode::Normal;
        }
        _ => {}
    }
}

fn handle_confirm_action(app: &mut App, action: Action) {
    match action {
        Action::Cancel => app.mode = AppMode::Normal,
        Action::TypeChar(c) => {
            if let AppMode::Confirm(ConfirmAction::PermanentDelete(_, ref mut text)) = app.mode {
                text.push(c);
            } else if let AppMode::Confirm(ConfirmAction::MoveItems(_, ref mut path)) = app.mode {
                path.push(c);
            }
        }
        Action::Backspace => {
            if let AppMode::Confirm(ConfirmAction::PermanentDelete(_, ref mut text)) = app.mode {
                text.pop();
            } else if let AppMode::Confirm(ConfirmAction::MoveItems(_, ref mut path)) = app.mode {
                path.pop();
            }
        }
        Action::Confirm => {
            // Take ownership of the mode to avoid borrow issues
            let old_mode = std::mem::replace(&mut app.mode, AppMode::Normal);
            match old_mode {
                AppMode::Confirm(ConfirmAction::TrashItems(targets)) => {
                    let paths: Vec<_> = targets.iter().map(|&n| app.tree.full_path(n)).collect();
                    match operations::trash_items(&paths) {
                        Ok(_) => {
                            for &n in &targets {
                                app.tree.remove_node(n);
                            }
                            app.marked.clear();
                            app.tree.propagate_sizes();
                            app.force_layout_update();
                            app.status_message = Some("Moved to trash".to_string());
                        }
                        Err(e) => {
                            app.status_message = Some(format!("Error: {}", e));
                        }
                    }
                }
                AppMode::Confirm(ConfirmAction::PermanentDelete(targets, ref text)) => {
                    if text == "yes" {
                        let paths: Vec<_> =
                            targets.iter().map(|&n| app.tree.full_path(n)).collect();
                        match operations::permanent_delete(&paths) {
                            Ok(_) => {
                                for &n in &targets {
                                    app.tree.remove_node(n);
                                }
                                app.marked.clear();
                                app.tree.propagate_sizes();
                                app.force_layout_update();
                                app.status_message =
                                    Some("Permanently deleted".to_string());
                            }
                            Err(e) => {
                                app.status_message = Some(format!("Error: {}", e));
                            }
                        }
                    }
                }
                AppMode::Confirm(ConfirmAction::MoveItems(targets, ref dest)) => {
                    let paths: Vec<_> = targets.iter().map(|&n| app.tree.full_path(n)).collect();
                    let dest_path = PathBuf::from(dest.as_str());
                    match operations::move_items(&paths, &dest_path) {
                        Ok(_) => {
                            for &n in &targets {
                                app.tree.remove_node(n);
                            }
                            app.marked.clear();
                            app.tree.propagate_sizes();
                            app.force_layout_update();
                            app.status_message = Some(format!("Moved to {}", dest));
                        }
                        Err(e) => {
                            app.status_message = Some(format!("Error: {}", e));
                        }
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

fn execute_command(app: &mut App, cmd: &str) {
    let parts: Vec<&str> = cmd.trim().splitn(2, ' ').collect();
    match parts.first().copied() {
        Some("delete") => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::TrashItems(targets));
            }
        }
        Some("move") if parts.len() > 1 => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::MoveItems(
                    targets,
                    parts[1].to_string(),
                ));
            }
        }
        Some("open") => {
            if let Some(idx) = app.selected_node() {
                let path = app.tree.full_path(idx);
                let _ = crate::platform::open_in_default(&path);
            }
        }
        Some("sort") if parts.len() > 1 => {
            app.status_message = Some(format!("Sort by: {}", parts[1]));
        }
        Some("rescan") => {
            app.status_message = Some("Rescan not yet implemented".to_string());
        }
        Some("filter") if parts.len() > 1 => {
            app.status_message = Some(format!("Filter: {}", parts[1]));
        }
        Some("exclude") if parts.len() > 1 => {
            app.exclude_patterns.push(parts[1].to_string());
            app.status_message = Some(format!("Excluding: {}", parts[1]));
        }
        _ => {
            app.status_message = Some(format!("Unknown command: {}", cmd));
        }
    }
}

use crate::operations;
```

- [ ] **Step 4: Verify it compiles (no tests yet — this is the integration glue)**

Run: `cargo build 2>&1 | tail -5`

Note: This will fail because `operations` and `ui` modules don't exist yet. We need stub files.

- [ ] **Step 5: Create stub operations.rs**

Write `src/operations.rs`:

```rust
use std::path::{Path, PathBuf};

pub fn trash_items(paths: &[PathBuf]) -> Result<(), String> {
    for path in paths {
        trash::delete(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn permanent_delete(paths: &[PathBuf]) -> Result<(), String> {
    for path in paths {
        if path.is_dir() {
            std::fs::remove_dir_all(path).map_err(|e| e.to_string())?;
        } else {
            std::fs::remove_file(path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn move_items(paths: &[PathBuf], dest: &Path) -> Result<(), String> {
    for path in paths {
        let file_name = path
            .file_name()
            .ok_or_else(|| "Invalid file name".to_string())?;
        let target = dest.join(file_name);
        std::fs::rename(path, &target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn copy_path_to_clipboard(path: &Path) {
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        let _ = clipboard.set_text(path.to_string_lossy().to_string());
    }
}
```

- [ ] **Step 6: Create stub ui/mod.rs**

Write `src/ui/mod.rs`:

```rust
pub mod treemap;
pub mod tree_panel;
pub mod status_bar;
pub mod command;
pub mod dialog;

use crate::app::App;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders};

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // For now, draw a placeholder
    let block = Block::default()
        .title("tuidiskstat")
        .borders(Borders::ALL);
    frame.render_widget(block, area);
}
```

- [ ] **Step 7: Create empty UI sub-module stubs**

Write `src/ui/treemap.rs`:

```rust
// Treemap rendering widget — implemented in Task 7
```

Write `src/ui/tree_panel.rs`:

```rust
// Tree panel widget — implemented in Task 9
```

Write `src/ui/status_bar.rs`:

```rust
// Status bar widget — implemented in Task 8
```

Write `src/ui/command.rs`:

```rust
// Command palette widget — implemented in Task 10
```

Write `src/ui/dialog.rs`:

```rust
// Dialog widget — implemented in Task 11
```

- [ ] **Step 8: Verify it compiles**

Run: `cargo build`
Expected: compiles successfully

- [ ] **Step 9: Commit**

```bash
git add src/app.rs src/input.rs src/main.rs src/operations.rs src/ui/
git commit -m "feat: add app state, event loop, input handling, and operations"
```

---

### Task 7: Treemap Rendering Widget

**Files:**
- Modify: `src/ui/treemap.rs` (full implementation)
- Modify: `src/ui/mod.rs` (wire up treemap widget)

- [ ] **Step 1: Implement the treemap rendering widget**

Write `src/ui/treemap.rs`:

```rust
use crate::app::App;
use crate::tree::{NodeKind, ScanState};
use crate::treemap::LayoutRect;
use ratatui::prelude::*;
use ratatui::widgets::Widget;

// Color palette for depth-based coloring
const DEPTH_COLORS: [Color; 8] = [
    Color::Rgb(74, 158, 255),  // blue
    Color::Rgb(255, 107, 107), // red
    Color::Rgb(107, 203, 119), // green
    Color::Rgb(255, 217, 61),  // yellow
    Color::Rgb(155, 89, 182),  // purple
    Color::Rgb(255, 159, 67),  // orange
    Color::Rgb(0, 206, 209),   // teal
    Color::Rgb(255, 105, 180), // pink
];

pub struct TreemapWidget<'a> {
    app: &'a App,
}

impl<'a> TreemapWidget<'a> {
    pub fn new(app: &'a App) -> Self {
        TreemapWidget { app }
    }

    fn color_for_node(&self, node_index: usize) -> Color {
        let node = self.app.tree.node(node_index);
        // Walk up to find depth from current_root
        let mut depth = 0;
        let mut current = node_index;
        while current != self.app.current_root {
            if let Some(parent) = self.app.tree.node(current).parent {
                current = parent;
                depth += 1;
            } else {
                break;
            }
        }

        let base = DEPTH_COLORS[depth % DEPTH_COLORS.len()];

        // Files get a lighter shade
        if node.kind == NodeKind::File {
            if let Color::Rgb(r, g, b) = base {
                return Color::Rgb(
                    r.saturating_add(40).min(255),
                    g.saturating_add(40).min(255),
                    b.saturating_add(40).min(255),
                );
            }
        }

        base
    }
}

impl<'a> Widget for TreemapWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.app.layout_rects.is_empty() {
            let msg = if self.app.scanning {
                "Scanning..."
            } else {
                "Empty directory"
            };
            let x = area.x + area.width / 2 - msg.len() as u16 / 2;
            let y = area.y + area.height / 2;
            if y < area.y + area.height && x < area.x + area.width {
                buf.set_string(x, y, msg, Style::default().fg(Color::DarkGray));
            }
            return;
        }

        // The layout is in "half-block" coordinates:
        //   x: 0..terminal_width
        //   y: 0..(terminal_height * 2)  — two vertical pixels per cell
        //
        // We need to render using half-block characters.
        // Each terminal cell covers two vertical "pixels":
        //   top pixel = y_cell * 2
        //   bottom pixel = y_cell * 2 + 1

        let term_w = area.width as usize;
        let term_h = area.height as usize;

        // Build a 2D grid of colors at half-block resolution
        let pixel_h = term_h * 2;
        let mut pixels: Vec<Vec<Option<(usize, Color)>>> =
            vec![vec![None; term_w]; pixel_h];

        for (rect_idx, rect) in self.app.layout_rects.iter().enumerate() {
            let color = self.color_for_node(rect.node_index);
            let is_selected = rect_idx == self.app.selected;
            let is_marked = self.app.marked.contains(&rect.node_index);

            let draw_color = if is_selected {
                Color::White
            } else if is_marked {
                Color::Rgb(255, 255, 100)
            } else {
                color
            };

            // Convert float coords to pixel coords, inset by 0.5px for borders
            let px_left = (rect.x + 0.5).floor() as usize;
            let px_top = (rect.y + 0.5).floor() as usize;
            let px_right = ((rect.x + rect.w - 0.5).floor() as usize).min(term_w.saturating_sub(1));
            let px_bottom =
                ((rect.y + rect.h - 0.5).floor() as usize).min(pixel_h.saturating_sub(1));

            for py in px_top..=px_bottom {
                if py >= pixel_h {
                    break;
                }
                for px in px_left..=px_right {
                    if px >= term_w {
                        break;
                    }
                    pixels[py][px] = Some((rect_idx, draw_color));
                }
            }
        }

        // Render half-block characters
        for cell_y in 0..term_h {
            let top_py = cell_y * 2;
            let bot_py = cell_y * 2 + 1;

            for cell_x in 0..term_w {
                let top = if top_py < pixel_h {
                    pixels[top_py][cell_x]
                } else {
                    None
                };
                let bot = if bot_py < pixel_h {
                    pixels[bot_py][cell_x]
                } else {
                    None
                };

                let sx = area.x + cell_x as u16;
                let sy = area.y + cell_y as u16;

                if sx >= area.x + area.width || sy >= area.y + area.height {
                    continue;
                }

                match (top, bot) {
                    (Some((_, tc)), Some((_, bc))) => {
                        // ▀ = top half block: fg = top color, bg = bottom color
                        buf.get_mut(sx, sy)
                            .set_char('▀')
                            .set_fg(tc)
                            .set_bg(bc);
                    }
                    (Some((_, tc)), None) => {
                        buf.get_mut(sx, sy)
                            .set_char('▀')
                            .set_fg(tc)
                            .set_bg(Color::Black);
                    }
                    (None, Some((_, bc))) => {
                        buf.get_mut(sx, sy)
                            .set_char('▄')
                            .set_fg(bc)
                            .set_bg(Color::Black);
                    }
                    (None, None) => {
                        buf.get_mut(sx, sy)
                            .set_char(' ')
                            .set_bg(Color::Black);
                    }
                }
            }
        }

        // Render labels on large-enough rectangles
        for (rect_idx, rect) in self.app.layout_rects.iter().enumerate() {
            let node = self.app.tree.node(rect.node_index);
            let label = node.name.to_string_lossy();
            let size_label = format_size(node.size);
            let full_label = format!("{} {}", label, size_label);

            // Convert to terminal cell coordinates
            let cell_x = (rect.x / 1.0).floor() as u16 + area.x + 1;
            let cell_y = (rect.y / 2.0).floor() as u16 + area.y;
            let cell_w = (rect.w / 1.0).floor() as usize;
            let cell_h = (rect.h / 2.0).floor() as usize;

            // Only render label if rect is big enough
            if cell_w >= 4 && cell_h >= 1 {
                let display_label = if full_label.len() <= cell_w - 2 {
                    full_label
                } else if label.len() <= cell_w - 2 {
                    label.to_string()
                } else if cell_w > 3 {
                    format!("{}…", &label[..cell_w - 3])
                } else {
                    continue;
                };

                let is_selected = rect_idx == self.app.selected;
                let style = if is_selected {
                    Style::default().fg(Color::Black).bg(Color::White)
                } else {
                    let bg = self.color_for_node(rect.node_index);
                    Style::default().fg(Color::Black).bg(bg)
                };

                if cell_y < area.y + area.height && cell_x < area.x + area.width {
                    let max_len = (area.x + area.width - cell_x) as usize;
                    let truncated = if display_label.len() > max_len {
                        &display_label[..max_len]
                    } else {
                        &display_label
                    };
                    buf.set_string(cell_x, cell_y, truncated, style);
                }
            }
        }
    }
}

pub fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    const TB: u64 = 1024 * GB;

    if bytes >= TB {
        format!("{:.1}T", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.1}G", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1}M", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1}K", bytes as f64 / KB as f64)
    } else {
        format!("{}B", bytes)
    }
}
```

- [ ] **Step 2: Implement status_bar.rs**

Write `src/ui/status_bar.rs`:

```rust
use crate::app::App;
use crate::ui::treemap::format_size;
use ratatui::prelude::*;
use ratatui::widgets::Widget;

pub struct StatusBarWidget<'a> {
    app: &'a App,
}

impl<'a> StatusBarWidget<'a> {
    pub fn new(app: &'a App) -> Self {
        StatusBarWidget { app }
    }
}

impl<'a> Widget for StatusBarWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let style = Style::default().bg(Color::DarkGray).fg(Color::White);

        // Fill background
        for x in area.x..area.x + area.width {
            buf.get_mut(x, area.y).set_char(' ').set_style(style);
        }

        // Left side: path
        let path = self.app.tree.full_path(self.app.current_root);
        let path_str = path.to_string_lossy();

        // Right side: stats
        let stats = if self.app.scanning {
            format!(
                "Scanning... {} files | {}",
                self.app.scan_file_count,
                format_size(self.app.scan_total_size)
            )
        } else {
            format!(
                "{} files | {}",
                self.app.tree.file_count(),
                format_size(self.app.tree.total_size())
            )
        };

        // Status message takes precedence on the left if present
        let left_text = if let Some(ref msg) = self.app.status_message {
            msg.as_str()
        } else {
            &path_str
        };

        let max_left = (area.width as usize).saturating_sub(stats.len() + 2);
        let truncated_left = if left_text.len() > max_left {
            &left_text[..max_left]
        } else {
            left_text
        };

        buf.set_string(area.x + 1, area.y, truncated_left, style);
        buf.set_string(
            area.x + area.width - stats.len() as u16 - 1,
            area.y,
            &stats,
            style,
        );
    }
}
```

- [ ] **Step 3: Wire up the rendering in ui/mod.rs**

Write `src/ui/mod.rs`:

```rust
pub mod command;
pub mod dialog;
pub mod status_bar;
pub mod tree_panel;
pub mod treemap;

use crate::app::{App, AppMode};
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Layout: breadcrumb (1 line) + treemap (fill) + status bar (1 line)
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // breadcrumb
            Constraint::Min(3),   // treemap
            Constraint::Length(1), // status bar
        ])
        .split(area);

    // Breadcrumb bar
    draw_breadcrumbs(frame, app, chunks[0]);

    // Main content area
    if app.show_tree_panel {
        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(30),
                Constraint::Percentage(70),
            ])
            .split(chunks[1]);

        tree_panel::TreePanelWidget::new(app).render(main_chunks[0], frame.buffer_mut());
        treemap::TreemapWidget::new(app).render(main_chunks[1], frame.buffer_mut());
    } else {
        treemap::TreemapWidget::new(app).render(chunks[1], frame.buffer_mut());
    }

    // Status bar
    status_bar::StatusBarWidget::new(app).render(chunks[2], frame.buffer_mut());

    // Overlays
    match &app.mode {
        AppMode::Command(text) => {
            draw_command_bar(frame, ":", text, area);
        }
        AppMode::Search(text) => {
            draw_command_bar(frame, "/", text, area);
        }
        AppMode::Help => {
            dialog::draw_help_overlay(frame, area);
        }
        AppMode::Detail => {
            if let Some(idx) = app.selected_node() {
                dialog::draw_detail_overlay(frame, app, idx, area);
            }
        }
        AppMode::Confirm(action) => {
            dialog::draw_confirm_dialog(frame, app, action, area);
        }
        AppMode::Normal => {}
    }
}

fn draw_breadcrumbs(frame: &mut Frame, app: &App, area: Rect) {
    let crumbs = app.breadcrumbs();
    let style = Style::default().bg(Color::Rgb(40, 40, 40)).fg(Color::White);
    let sep_style = Style::default()
        .bg(Color::Rgb(40, 40, 40))
        .fg(Color::DarkGray);

    // Fill background
    for x in area.x..area.x + area.width {
        frame
            .buffer_mut()
            .get_mut(x, area.y)
            .set_char(' ')
            .set_style(style);
    }

    let mut x = area.x + 1;
    for (i, (_, name)) in crumbs.iter().enumerate() {
        if i > 0 {
            if x < area.x + area.width {
                frame
                    .buffer_mut()
                    .set_string(x, area.y, " > ", sep_style);
                x += 3;
            }
        }

        let num_style = Style::default()
            .bg(Color::Rgb(40, 40, 40))
            .fg(Color::Yellow);
        if x < area.x + area.width {
            let num = format!("{}", i);
            frame.buffer_mut().set_string(x, area.y, &num, num_style);
            x += num.len() as u16;
        }
        if x < area.x + area.width {
            frame.buffer_mut().set_string(x, area.y, ":", sep_style);
            x += 1;
        }
        if x < area.x + area.width {
            let max_len = (area.x + area.width - x) as usize;
            let display = if name.len() > max_len {
                &name[..max_len]
            } else {
                name
            };
            frame.buffer_mut().set_string(x, area.y, display, style);
            x += display.len() as u16;
        }
    }
}

fn draw_command_bar(frame: &mut Frame, prefix: &str, text: &str, area: Rect) {
    let y = area.y + area.height - 1;
    let style = Style::default().bg(Color::Black).fg(Color::White);

    for x in area.x..area.x + area.width {
        frame
            .buffer_mut()
            .get_mut(x, y)
            .set_char(' ')
            .set_style(style);
    }

    let display = format!("{}{}", prefix, text);
    frame.buffer_mut().set_string(area.x, y, &display, style);
}
```

- [ ] **Step 4: Verify it compiles**

Run: `cargo build`
Expected: compiles (dialog and tree_panel stubs are fine — they're used but empty)

- [ ] **Step 5: Commit**

```bash
git add src/ui/
git commit -m "feat: add treemap rendering widget with half-block characters and status bar"
```

---

### Task 8: Tree Panel Widget

**Files:**
- Modify: `src/ui/tree_panel.rs` (full implementation)

- [ ] **Step 1: Implement tree_panel.rs**

Write `src/ui/tree_panel.rs`:

```rust
use crate::app::App;
use crate::tree::NodeKind;
use crate::ui::treemap::format_size;
use ratatui::prelude::*;
use ratatui::widgets::Widget;

pub struct TreePanelWidget<'a> {
    app: &'a App,
}

impl<'a> TreePanelWidget<'a> {
    pub fn new(app: &'a App) -> Self {
        TreePanelWidget { app }
    }
}

impl<'a> Widget for TreePanelWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let style = Style::default().bg(Color::Rgb(30, 30, 30));

        // Fill background
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                buf.get_mut(x, y).set_char(' ').set_style(style);
            }
        }

        // Title
        let title_style = Style::default()
            .fg(Color::White)
            .bg(Color::Rgb(30, 30, 30))
            .add_modifier(Modifier::BOLD);
        buf.set_string(area.x + 1, area.y, "Directory Tree", title_style);

        // Collect visible tree entries
        let mut entries: Vec<TreeEntry> = Vec::new();
        let root = self.app.current_root;
        collect_tree_entries(self.app, root, 0, &mut entries, area.height as usize - 2);

        let parent_size = self.app.tree.node(root).size.max(1);
        let bar_width = (area.width as usize).saturating_sub(20); // space for name + size

        for (i, entry) in entries.iter().enumerate() {
            let y = area.y + 1 + i as u16;
            if y >= area.y + area.height {
                break;
            }

            let node = self.app.tree.node(entry.node_index);
            let indent = "  ".repeat(entry.depth);
            let icon = if node.kind == NodeKind::Directory {
                "▸ "
            } else {
                "  "
            };
            let name = node.name.to_string_lossy();
            let size_str = format_size(node.size);

            let is_selected = Some(entry.node_index) == self.app.selected_node();
            let entry_style = if is_selected {
                Style::default().fg(Color::Black).bg(Color::White)
            } else {
                Style::default()
                    .fg(Color::White)
                    .bg(Color::Rgb(30, 30, 30))
            };

            let label = format!("{}{}{}", indent, icon, name);
            let max_name_len = (area.width as usize).saturating_sub(size_str.len() + 3);
            let truncated = if label.len() > max_name_len {
                &label[..max_name_len]
            } else {
                &label
            };

            buf.set_string(area.x + 1, y, truncated, entry_style);

            // Size on the right
            let size_x = area.x + area.width - size_str.len() as u16 - 1;
            if size_x > area.x {
                buf.set_string(size_x, y, &size_str, entry_style);
            }

            // Percentage bar
            if bar_width > 5 && node.size > 0 {
                let pct = node.size as f64 / parent_size as f64;
                let filled = ((pct * bar_width as f64) as usize).max(1).min(bar_width);
                let bar_x = area.x + max_name_len as u16 + 2;
                let bar_style = Style::default()
                    .fg(Color::Rgb(74, 158, 255))
                    .bg(Color::Rgb(30, 30, 30));
                for bx in 0..filled {
                    let x = bar_x + bx as u16;
                    if x < size_x.saturating_sub(1) {
                        buf.get_mut(x, y).set_char('█').set_style(bar_style);
                    }
                }
            }
        }
    }
}

struct TreeEntry {
    node_index: usize,
    depth: usize,
}

fn collect_tree_entries(app: &App, node: usize, depth: usize, entries: &mut Vec<TreeEntry>, max: usize) {
    if entries.len() >= max {
        return;
    }

    let children = app.tree.children_sorted_by_size(node);
    for &child in &children {
        if entries.len() >= max {
            break;
        }
        let child_node = app.tree.node(child);
        entries.push(TreeEntry {
            node_index: child,
            depth,
        });

        // Expand directories up to a limited depth
        if child_node.kind == NodeKind::Directory && depth < 3 {
            collect_tree_entries(app, child, depth + 1, entries, max);
        }
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo build`
Expected: compiles

- [ ] **Step 3: Commit**

```bash
git add src/ui/tree_panel.rs
git commit -m "feat: add side tree panel with size bars"
```

---

### Task 9: Dialog Overlays (Help, Detail, Confirm)

**Files:**
- Modify: `src/ui/dialog.rs` (full implementation)

- [ ] **Step 1: Implement dialog.rs**

Write `src/ui/dialog.rs`:

```rust
use crate::app::{App, ConfirmAction};
use crate::tree::NodeKind;
use crate::ui::treemap::format_size;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

pub fn draw_help_overlay(frame: &mut Frame, area: Rect) {
    let popup = centered_rect(60, 70, area);
    frame.render_widget(Clear, popup);

    let help_text = vec![
        Line::from(Span::styled(
            "Keyboard Shortcuts",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled("Navigation", Style::default().fg(Color::Cyan))),
        Line::from("  ↑/k ↓/j ←/h →/l   Move highlight"),
        Line::from("  Enter               Zoom into directory"),
        Line::from("  Backspace / u       Zoom out"),
        Line::from("  1-9                 Jump to breadcrumb"),
        Line::from("  Tab                 Toggle tree panel"),
        Line::from(""),
        Line::from(Span::styled("Actions", Style::default().fg(Color::Cyan))),
        Line::from("  d                   Delete (trash)"),
        Line::from("  D                   Permanent delete"),
        Line::from("  m                   Move"),
        Line::from("  o                   Open in default app"),
        Line::from("  y                   Copy path to clipboard"),
        Line::from("  Space               Mark/unmark for batch"),
        Line::from(""),
        Line::from(Span::styled("Other", Style::default().fg(Color::Cyan))),
        Line::from("  :                   Command palette"),
        Line::from("  /                   Search"),
        Line::from("  i                   Item detail"),
        Line::from("  ?                   This help"),
        Line::from("  q                   Quit"),
        Line::from(""),
        Line::from(Span::styled(
            "Press q/Esc/? to close",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let paragraph = Paragraph::new(help_text)
        .block(
            Block::default()
                .title(" Help ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow)),
        )
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, popup);
}

pub fn draw_detail_overlay(frame: &mut Frame, app: &App, node_idx: usize, area: Rect) {
    let popup = centered_rect(50, 40, area);
    frame.render_widget(Clear, popup);

    let node = app.tree.node(node_idx);
    let full_path = app.tree.full_path(node_idx);

    let kind_str = match node.kind {
        NodeKind::File => "File",
        NodeKind::Directory => "Directory",
        NodeKind::Symlink => "Symlink",
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Path: ", Style::default().fg(Color::Cyan)),
            Span::raw(full_path.to_string_lossy().to_string()),
        ]),
        Line::from(vec![
            Span::styled("Type: ", Style::default().fg(Color::Cyan)),
            Span::raw(kind_str),
        ]),
        Line::from(vec![
            Span::styled("Size: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!(
                "{} ({} bytes)",
                format_size(node.size),
                node.size
            )),
        ]),
    ];

    if node.kind == NodeKind::Directory {
        let child_count = node.children.len();
        lines.push(Line::from(vec![
            Span::styled("Children: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!("{}", child_count)),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Press Esc/i to close",
        Style::default().fg(Color::DarkGray),
    )));

    let paragraph = Paragraph::new(lines)
        .block(
            Block::default()
                .title(" Detail ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan)),
        )
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, popup);
}

pub fn draw_confirm_dialog(frame: &mut Frame, app: &App, action: &ConfirmAction, area: Rect) {
    let popup = centered_rect(50, 30, area);
    frame.render_widget(Clear, popup);

    let (title, lines) = match action {
        ConfirmAction::TrashItems(targets) => {
            let total_size: u64 = targets.iter().map(|&n| app.tree.node(n).size).sum();
            let title = " Confirm Delete ";
            let lines = vec![
                Line::from(format!(
                    "Move {} item(s) to trash?",
                    targets.len()
                )),
                Line::from(format!("Total size: {}", format_size(total_size))),
                Line::from(""),
                Line::from(Span::styled(
                    "Press Enter to confirm, Esc to cancel",
                    Style::default().fg(Color::DarkGray),
                )),
            ];
            (title, lines)
        }
        ConfirmAction::PermanentDelete(targets, text) => {
            let total_size: u64 = targets.iter().map(|&n| app.tree.node(n).size).sum();
            let title = " PERMANENT DELETE ";
            let lines = vec![
                Line::from(Span::styled(
                    "⚠ This cannot be undone!",
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                )),
                Line::from(format!(
                    "Permanently delete {} item(s)?",
                    targets.len()
                )),
                Line::from(format!("Total size: {}", format_size(total_size))),
                Line::from(""),
                Line::from("Type \"yes\" to confirm:"),
                Line::from(Span::styled(
                    format!("> {}", text),
                    Style::default().fg(Color::Yellow),
                )),
            ];
            (title, lines)
        }
        ConfirmAction::MoveItems(targets, path) => {
            let title = " Move Items ";
            let lines = vec![
                Line::from(format!("Move {} item(s) to:", targets.len())),
                Line::from(""),
                Line::from(Span::styled(
                    format!("> {}", path),
                    Style::default().fg(Color::Yellow),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Press Enter to confirm, Esc to cancel",
                    Style::default().fg(Color::DarkGray),
                )),
            ];
            (title, lines)
        }
    };

    let border_color = match action {
        ConfirmAction::PermanentDelete(_, _) => Color::Red,
        _ => Color::Yellow,
    };

    let paragraph = Paragraph::new(lines)
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color)),
        )
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, popup);
}

/// Create a centered rect of given percentage width/height within the area.
fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo build`
Expected: compiles

- [ ] **Step 3: Commit**

```bash
git add src/ui/dialog.rs
git commit -m "feat: add help overlay, detail popup, and confirmation dialogs"
```

---

### Task 10: Command Palette Widget

**Files:**
- Modify: `src/ui/command.rs` (full implementation)

- [ ] **Step 1: Implement command.rs**

Write `src/ui/command.rs`:

```rust
// The command bar rendering is handled inline in ui/mod.rs::draw_command_bar.
// This module is reserved for future command palette enhancements
// (tab-completion, command history, fuzzy matching).
```

Note: The command bar is already implemented in `ui/mod.rs` as `draw_command_bar()`. This stub reserves the module for future tab-completion logic.

- [ ] **Step 2: Verify it compiles**

Run: `cargo build`
Expected: compiles

- [ ] **Step 3: Commit**

```bash
git add src/ui/command.rs
git commit -m "feat: add command palette module stub"
```

---

### Task 11: File Operations Tests

**Files:**
- Create: `tests/operations_tests.rs`

- [ ] **Step 1: Write tests for file operations**

Write `tests/operations_tests.rs`:

```rust
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;
use tuidiskstat::operations::{move_items, permanent_delete};

#[test]
fn test_permanent_delete_file() {
    let tmp = TempDir::new().unwrap();
    let file_path = tmp.path().join("delete_me.txt");
    fs::write(&file_path, "delete this").unwrap();

    assert!(file_path.exists());
    permanent_delete(&[file_path.clone()]).unwrap();
    assert!(!file_path.exists());
}

#[test]
fn test_permanent_delete_directory() {
    let tmp = TempDir::new().unwrap();
    let dir_path = tmp.path().join("delete_dir");
    fs::create_dir(&dir_path).unwrap();
    fs::write(dir_path.join("inner.txt"), "inner").unwrap();

    assert!(dir_path.exists());
    permanent_delete(&[dir_path.clone()]).unwrap();
    assert!(!dir_path.exists());
}

#[test]
fn test_move_items() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("source.txt");
    let dest_dir = tmp.path().join("dest");
    fs::write(&src, "move me").unwrap();
    fs::create_dir(&dest_dir).unwrap();

    move_items(&[src.clone()], &dest_dir).unwrap();

    assert!(!src.exists());
    assert!(dest_dir.join("source.txt").exists());
    let content = fs::read_to_string(dest_dir.join("source.txt")).unwrap();
    assert_eq!(content, "move me");
}

#[test]
fn test_move_multiple_items() {
    let tmp = TempDir::new().unwrap();
    let a = tmp.path().join("a.txt");
    let b = tmp.path().join("b.txt");
    let dest = tmp.path().join("dest");
    fs::write(&a, "aaa").unwrap();
    fs::write(&b, "bbb").unwrap();
    fs::create_dir(&dest).unwrap();

    move_items(&[a.clone(), b.clone()], &dest).unwrap();

    assert!(!a.exists());
    assert!(!b.exists());
    assert!(dest.join("a.txt").exists());
    assert!(dest.join("b.txt").exists());
}

#[test]
fn test_trash_items() {
    // Skip this test in CI — trash may not be available
    if std::env::var("CI").is_ok() {
        return;
    }

    let tmp = TempDir::new().unwrap();
    let file_path = tmp.path().join("trash_me.txt");
    fs::write(&file_path, "trash this").unwrap();

    assert!(file_path.exists());
    tuidiskstat::operations::trash_items(&[file_path.clone()]).unwrap();
    assert!(!file_path.exists());
}
```

- [ ] **Step 2: Run tests**

Run: `cargo test --test operations_tests`
Expected: all tests pass

- [ ] **Step 3: Commit**

```bash
git add tests/operations_tests.rs
git commit -m "test: add file operations integration tests"
```

---

### Task 12: End-to-End Smoke Test

**Files:**
- No new files — just run and verify

- [ ] **Step 1: Run all tests**

Run: `cargo test`
Expected: all tests pass

- [ ] **Step 2: Run the binary on a small directory**

Run: `cargo run -- /tmp`
Expected: TUI launches, treemap renders, scan completes. Press `q` to quit.

- [ ] **Step 3: Test key interactions**

Manual test checklist:
- Arrow keys move the selection highlight
- `Enter` zooms into a directory
- `Backspace` zooms out
- `Tab` toggles the tree panel
- `?` shows help
- `i` shows detail
- `:` opens command bar
- `/` opens search bar
- `Esc` closes overlays
- `q` quits

- [ ] **Step 4: Fix any issues found during smoke testing**

Address any compilation warnings, rendering glitches, or crashes.

- [ ] **Step 5: Commit any fixes**

```bash
git add -A
git commit -m "fix: address issues found during smoke testing"
```

---

### Task 13: Polish and Final Cleanup

**Files:**
- Modify: `src/ui/treemap.rs` (scanning indicator)
- Modify: `src/app.rs` (clear status message on next action)

- [ ] **Step 1: Add scanning indicator to in-progress directories**

In `src/ui/treemap.rs`, in the `color_for_node` method, add special treatment for nodes with `ScanState::Scanning` or `ScanState::Pending`:

After the existing `color_for_node` method, the pixel-drawing loop should use a dimmed/striped pattern for incomplete nodes. Add this check in the pixel loop:

In `src/ui/treemap.rs`, modify the pixel fill loop to dim colors for scanning nodes:

```rust
// Inside the rect_idx loop, after computing draw_color:
let node = self.app.tree.node(rect.node_index);
let draw_color = if is_selected {
    Color::White
} else if is_marked {
    Color::Rgb(255, 255, 100)
} else if node.scan_state != ScanState::Complete {
    // Dim incomplete nodes
    if let Color::Rgb(r, g, b) = color {
        Color::Rgb(r / 2, g / 2, b / 2)
    } else {
        Color::DarkGray
    }
} else {
    color
};
```

- [ ] **Step 2: Clear status message on next keypress**

In `src/main.rs`, in `handle_action`, add at the top of the function:

```rust
fn handle_action(app: &mut App, action: Action) {
    // Clear status message on any keypress
    if !matches!(action, Action::None) {
        app.status_message = None;
    }
    // ... rest of function
}
```

- [ ] **Step 3: Add ScanState import to ui/treemap.rs**

Make sure `use crate::tree::ScanState;` is in the imports of `src/ui/treemap.rs`.

- [ ] **Step 4: Verify it compiles and runs**

Run: `cargo build && cargo run -- /tmp`
Expected: compiles, runs, scanning directories appear dimmed

- [ ] **Step 5: Run all tests one final time**

Run: `cargo test`
Expected: all tests pass

- [ ] **Step 6: Commit**

```bash
git add src/ui/treemap.rs src/main.rs
git commit -m "feat: add scanning indicators and auto-clear status messages"
```
