use crate::scanner::{spawn_scanner, ScanMessage};
use crate::tree::{FileTree, NodeKind, ScanState};
use crate::treemap::{squarify, LayoutRect};
use crossbeam_channel::Receiver;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmAction {
    TrashItems(Vec<usize>),
    PermanentDelete(Vec<usize>, String),
    MoveItems(Vec<usize>, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppMode {
    Normal,
    Command(String),
    Search(String),
    Confirm(ConfirmAction),
    Help,
    Detail,
}

pub struct App {
    pub tree: FileTree,
    pub mode: AppMode,
    pub should_quit: bool,
    pub show_tree_panel: bool,
    pub marked: Vec<usize>,
    pub selected: Option<usize>,
    pub zoom_root: usize,
    pub layout: Vec<LayoutRect>,
    pub status_message: Option<String>,
    pub exclude_patterns: Vec<String>,
    pub no_trash: bool,
    pub scanning: bool,

    scan_rx: Receiver<ScanMessage>,
    path_to_node: HashMap<PathBuf, usize>,
    root_path: PathBuf,
    last_layout_update: Option<Instant>,
    layout_width: f64,
    layout_height: f64,
}

impl App {
    pub fn new(
        root_path: PathBuf,
        exclude_patterns: Vec<String>,
        max_depth: Option<usize>,
        no_trash: bool,
    ) -> Self {
        let rx = spawn_scanner(root_path.clone(), exclude_patterns.clone(), max_depth);
        let tree = FileTree::new(root_path.clone());

        let mut path_to_node = HashMap::new();
        path_to_node.insert(root_path.clone(), 0);

        App {
            tree,
            mode: AppMode::Normal,
            should_quit: false,
            show_tree_panel: false,
            marked: Vec::new(),
            selected: None,
            zoom_root: 0,
            layout: Vec::new(),
            status_message: None,
            exclude_patterns,
            no_trash,
            scanning: true,
            scan_rx: rx,
            path_to_node,
            root_path,
            last_layout_update: None,
            layout_width: 0.0,
            layout_height: 0.0,
        }
    }

    pub fn process_scan_messages(&mut self) {
        let mut count = 0;
        loop {
            if count >= 1000 {
                break;
            }
            match self.scan_rx.try_recv() {
                Ok(ScanMessage::Entry(entry)) => {
                    let node_idx = self.ensure_node_for_path(&entry.path, entry.is_dir, entry.is_symlink, entry.size);
                    let _ = node_idx;
                    count += 1;
                }
                Ok(ScanMessage::Error(_)) => {
                    count += 1;
                }
                Ok(ScanMessage::Done) => {
                    self.scanning = false;
                    self.tree.propagate_sizes();
                    self.force_layout_update();
                    break;
                }
                Err(_) => break,
            }
        }

        if count > 0 && self.scanning {
            // Throttle layout updates during scanning to 200ms
            let should_update = match self.last_layout_update {
                None => true,
                Some(t) => t.elapsed() >= Duration::from_millis(200),
            };
            if should_update {
                self.tree.propagate_sizes();
                self.recompute_layout();
                self.last_layout_update = Some(Instant::now());
            }
        }
    }

    fn ensure_node_for_path(&mut self, path: &PathBuf, is_dir: bool, is_symlink: bool, size: u64) -> usize {
        if let Some(&idx) = self.path_to_node.get(path) {
            return idx;
        }

        let parent_path = match path.parent() {
            Some(p) => p.to_path_buf(),
            None => return 0,
        };

        let parent_idx = self.ensure_parent_node(&parent_path);

        let name = path.file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| OsString::from(path.to_string_lossy().as_ref()));

        let kind = if is_symlink {
            NodeKind::Symlink
        } else if is_dir {
            NodeKind::Directory
        } else {
            NodeKind::File
        };

        let idx = self.tree.add_child(parent_idx, name, kind, size);
        self.path_to_node.insert(path.clone(), idx);
        idx
    }

    fn ensure_parent_node(&mut self, path: &PathBuf) -> usize {
        if let Some(&idx) = self.path_to_node.get(path) {
            return idx;
        }

        if path == &self.root_path {
            return 0;
        }

        let parent_path = match path.parent() {
            Some(p) => p.to_path_buf(),
            None => return 0,
        };

        let parent_idx = self.ensure_parent_node(&parent_path);

        let name = path.file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| OsString::from(path.to_string_lossy().as_ref()));

        let idx = self.tree.find_or_create_child_dir(parent_idx, name);
        self.path_to_node.insert(path.clone(), idx);
        idx
    }

    pub fn update_layout(&mut self, width: f64, height: f64) {
        if (width - self.layout_width).abs() > 0.5 || (height - self.layout_height).abs() > 0.5 {
            self.layout_width = width;
            self.layout_height = height;
            self.recompute_layout();
        } else if !self.scanning {
            // Always recompute when not scanning and dimensions match
            // (handles zoom root changes etc.)
        }
    }

    fn recompute_layout(&mut self) {
        if self.layout_width <= 0.0 || self.layout_height <= 0.0 {
            self.layout = Vec::new();
            return;
        }

        let children = self.tree.children_sorted_by_size(self.zoom_root);
        let items: Vec<(usize, u64)> = children
            .iter()
            .map(|&c| (c, self.tree.node(c).size))
            .collect();

        self.layout = squarify(&items, 0.0, 0.0, self.layout_width, self.layout_height);

        // Auto-select first item if nothing selected
        if self.selected.is_none() && !self.layout.is_empty() {
            self.selected = Some(self.layout[0].node_index);
        }
    }

    pub fn force_layout_update(&mut self) {
        self.recompute_layout();
        self.last_layout_update = Some(Instant::now());
    }

    pub fn selected_node(&self) -> Option<usize> {
        self.selected
    }

    pub fn zoom_in(&mut self) {
        if let Some(sel) = self.selected {
            let node = self.tree.node(sel);
            if node.kind == NodeKind::Directory && !node.children.is_empty() {
                self.zoom_root = sel;
                self.selected = None;
                self.recompute_layout();
                self.tree.set_scan_state(sel, ScanState::Scanning);
            }
        }
    }

    pub fn zoom_out(&mut self) {
        if self.zoom_root == 0 {
            return;
        }
        let parent = self.tree.node(self.zoom_root).parent;
        if let Some(p) = parent {
            self.selected = Some(self.zoom_root);
            self.zoom_root = p;
            self.recompute_layout();
        }
    }

    pub fn zoom_to_breadcrumb(&mut self, n: usize) {
        let crumbs = self.breadcrumbs();
        // n is 1-based index
        if n > 0 && n <= crumbs.len() {
            let target = crumbs[n - 1];
            if target != self.zoom_root {
                self.selected = Some(self.zoom_root);
                self.zoom_root = target;
                self.recompute_layout();
            }
        }
    }

    pub fn breadcrumbs(&self) -> Vec<usize> {
        let mut crumbs = Vec::new();
        let mut current = self.zoom_root;
        loop {
            crumbs.push(current);
            match self.tree.node(current).parent {
                Some(p) => current = p,
                None => break,
            }
        }
        crumbs.reverse();
        crumbs
    }

    pub fn toggle_mark(&mut self) {
        if let Some(sel) = self.selected {
            if let Some(pos) = self.marked.iter().position(|&x| x == sel) {
                self.marked.remove(pos);
            } else {
                self.marked.push(sel);
            }
        }
    }

    pub fn action_targets(&self) -> Vec<usize> {
        if !self.marked.is_empty() {
            self.marked.clone()
        } else if let Some(sel) = self.selected {
            vec![sel]
        } else {
            Vec::new()
        }
    }

    pub fn move_selection(&mut self, dx: i32, dy: i32) {
        if self.layout.is_empty() {
            return;
        }

        let current_rect = self.selected.and_then(|sel| {
            self.layout.iter().find(|r| r.node_index == sel).cloned()
        });

        let Some(cur) = current_rect else {
            // Nothing selected, pick first
            if !self.layout.is_empty() {
                self.selected = Some(self.layout[0].node_index);
            }
            return;
        };

        let cx = cur.x + cur.w / 2.0;
        let cy = cur.y + cur.h / 2.0;

        let mut best: Option<(f64, usize)> = None;

        for rect in &self.layout {
            if rect.node_index == cur.node_index {
                continue;
            }

            let rx = rect.x + rect.w / 2.0;
            let ry = rect.y + rect.h / 2.0;

            let ddx = rx - cx;
            let ddy = ry - cy;

            // Check that movement is in the correct direction
            let in_direction = match (dx, dy) {
                (1, 0) => ddx > 0.0,
                (-1, 0) => ddx < 0.0,
                (0, 1) => ddy > 0.0,
                (0, -1) => ddy < 0.0,
                _ => true,
            };

            if !in_direction {
                continue;
            }

            let dist = (ddx * ddx + ddy * ddy).sqrt();
            if let Some((best_dist, _)) = best {
                if dist < best_dist {
                    best = Some((dist, rect.node_index));
                }
            } else {
                best = Some((dist, rect.node_index));
            }
        }

        if let Some((_, idx)) = best {
            self.selected = Some(idx);
        }
    }
}
