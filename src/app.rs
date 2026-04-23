use crate::scanner::{spawn_scanner, ScanMessage};
use crate::tree::{FileTree, NodeKind};
use crate::treemap::{squarify, LayoutRect};
use crossbeam_channel::Receiver;
use std::collections::{HashMap, HashSet};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivePane {
    Treemap,
    TreePanel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeViewMode {
    Directory,
    FileTypes,
}

/// A row in the file-type breakdown view.
#[derive(Debug, Clone)]
pub enum TypeEntry {
    /// A category header: (label, total_size, file_count, is_expanded)
    Category {
        label: String,
        total_size: u64,
        file_count: usize,
        expanded: bool,
    },
    /// An individual file within an expanded category.
    File { node_index: usize },
}

/// Map file extensions to display categories.
fn file_type_category(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "svg" | "webp" | "ico" | "tiff" | "tif" | "heic" | "heif" | "raw" | "cr2" | "nef" | "avif" => "Images",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" | "3gp" => "Videos",
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "wma" | "m4a" | "opus" | "aiff" | "alac" => "Audio",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp" | "rtf" | "epub" | "mobi" => "Documents",
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "zst" | "lz4" | "tgz" | "tbz2" | "cab" | "iso" | "dmg" => "Archives",
        "rs" | "py" | "js" | "ts" | "jsx" | "tsx" | "go" | "c" | "cpp" | "h" | "hpp" | "java" | "rb" | "php" | "swift" | "kt" | "cs" | "lua" | "sh" | "bash" | "zsh" | "fish" | "pl" | "r" | "scala" | "zig" | "nim" | "v" | "d" | "asm" | "s" => "Source Code",
        "html" | "htm" | "css" | "scss" | "sass" | "less" | "xml" | "json" | "yaml" | "yml" | "toml" | "ini" | "cfg" | "conf" | "csv" | "tsv" | "md" | "markdown" | "txt" | "log" | "env" => "Text/Config",
        "exe" | "dll" | "so" | "dylib" | "a" | "lib" | "o" | "obj" | "wasm" | "class" | "pyc" | "pyo" | "elc" => "Binaries",
        "sqlite" | "db" | "mdb" | "sql" | "bak" | "dump" => "Databases",
        "ttf" | "otf" | "woff" | "woff2" | "eot" => "Fonts",
        _ => "Other",
    }
}

pub struct App {
    pub tree: FileTree,
    pub mode: AppMode,
    pub should_quit: bool,
    pub show_tree_panel: bool,
    pub show_detail_pane: bool,
    pub active_pane: ActivePane,
    pub marked: Vec<usize>,
    pub selected: Option<usize>,
    pub zoom_root: usize,
    pub layout: Vec<LayoutRect>,
    /// Indices into `layout` for direct children of zoom_root (navigable blocks).
    pub top_level_indices: Vec<usize>,
    /// Flattened tree entries for tree panel: (node_index, depth).
    pub tree_entries: Vec<(usize, usize)>,
    /// Currently highlighted index in tree_entries.
    pub tree_cursor: usize,
    /// Directories explicitly expanded in the tree panel (node indices).
    /// Directories are collapsed by default; only those in this set show children.
    pub expanded: HashSet<usize>,
    /// Current tree panel view mode.
    pub tree_view_mode: TreeViewMode,
    /// File type breakdown entries (built from tree data).
    pub type_entries: Vec<TypeEntry>,
    /// Cursor position in type_entries view.
    pub type_cursor: usize,
    /// Which category labels are expanded in the type view.
    pub expanded_categories: HashSet<String>,
    pub status_message: Option<String>,
    pub exclude_patterns: Vec<String>,
    pub no_trash: bool,
    pub scanning: bool,

    /// Screen regions for mouse hit-testing (set during render).
    pub treemap_area: Option<(u16, u16, u16, u16)>,  // x, y, w, h
    pub tree_panel_area: Option<(u16, u16, u16, u16)>,
    /// Scroll offset used by the tree panel (for mouse row mapping).
    pub tree_scroll_offset: usize,

    scan_rx: Receiver<ScanMessage>,
    path_to_node: HashMap<PathBuf, usize>,
    root_path: PathBuf,
    last_layout_update: Option<Instant>,
    layout_width: f64,
    layout_height: f64,
    pub layout_dirty: bool,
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
            show_detail_pane: true,
            active_pane: ActivePane::Treemap,
            marked: Vec::new(),
            selected: None,
            zoom_root: 0,
            layout: Vec::new(),
            top_level_indices: Vec::new(),
            tree_entries: Vec::new(),
            tree_cursor: 0,
            expanded: HashSet::new(),
            tree_view_mode: TreeViewMode::Directory,
            type_entries: Vec::new(),
            type_cursor: 0,
            expanded_categories: HashSet::new(),
            status_message: None,
            exclude_patterns,
            no_trash,
            scanning: true,
            treemap_area: None,
            tree_panel_area: None,
            tree_scroll_offset: 0,
            scan_rx: rx,
            path_to_node,
            root_path,
            last_layout_update: None,
            layout_width: 0.0,
            layout_height: 0.0,
            layout_dirty: true,
        }
    }

    pub fn process_scan_messages(&mut self) {
        let start = Instant::now();
        // Time budget: yield back to the event loop within 15ms so UI stays
        // responsive at ~60fps input handling even during heavy scanning.
        let budget = Duration::from_millis(15);
        let mut any_processed = false;

        loop {
            if start.elapsed() >= budget {
                break;
            }
            match self.scan_rx.try_recv() {
                Ok(ScanMessage::Batch(entries)) => {
                    for entry in entries {
                        let is_new = !self.path_to_node.contains_key(&entry.path);
                        let node_idx = self.ensure_node_for_path(
                            &entry.path, entry.is_dir, entry.is_symlink, entry.size,
                        );
                        let node = self.tree.node_mut(node_idx);
                        node.modified = entry.modified;
                        node.readonly = entry.readonly;

                        if is_new && entry.size > 0 {
                            self.tree.add_size_to_ancestors(node_idx, entry.size);
                        }
                    }
                    any_processed = true;
                }
                Ok(ScanMessage::Error(_)) => {
                    any_processed = true;
                }
                Ok(ScanMessage::Done) => {
                    self.scanning = false;
                    self.tree.propagate_sizes();
                    self.force_layout_update();
                    return;
                }
                Err(_) => break,
            }
        }

        if any_processed && self.scanning {
            let should_update = match self.last_layout_update {
                None => true,
                Some(t) => t.elapsed() >= Duration::from_millis(250),
            };
            if should_update {
                self.layout_dirty = true;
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
        let dims_changed = (width - self.layout_width).abs() > 0.5
            || (height - self.layout_height).abs() > 0.5;

        if dims_changed {
            self.layout_width = width;
            self.layout_height = height;
            self.layout_dirty = true;
        }

        if self.layout_dirty {
            self.recompute_layout();
            self.layout_dirty = false;
        }
    }

    fn recompute_layout(&mut self) {
        if self.layout_width <= 0.0 || self.layout_height <= 0.0 {
            self.layout = Vec::new();
            self.top_level_indices = Vec::new();
            return;
        }

        self.layout = Vec::new();
        self.top_level_indices = Vec::new();

        // First, squarify direct children to get top-level rects
        let children = self.tree.children_sorted_by_size(self.zoom_root);
        let items: Vec<(usize, u64)> = children
            .iter()
            .map(|&c| (c, self.tree.node(c).size))
            .collect();

        let top_rects = squarify(&items, 0.0, 0.0, self.layout_width, self.layout_height);

        for rect in &top_rects {
            let idx = self.layout.len();
            self.top_level_indices.push(idx);
            self.layout.push(rect.clone());

            // Recurse into directories for nested visualization
            let child_node = self.tree.node(rect.node_index);
            if child_node.kind == NodeKind::Directory && !child_node.children.is_empty() {
                let inset = 1.0;
                let inner_x = rect.x + inset;
                let inner_y = rect.y + inset;
                let inner_w = rect.w - inset * 2.0;
                let inner_h = rect.h - inset * 2.0;
                if inner_w > 3.0 && inner_h > 2.0 {
                    self.layout_recursive(rect.node_index, inner_x, inner_y, inner_w, inner_h, 1);
                }
            }
        }

        // Auto-select first top-level item if selection not in top-level set
        let sel_is_top = self.selected
            .map(|s| self.top_level_indices.iter().any(|&i| self.layout[i].node_index == s))
            .unwrap_or(false);
        if !sel_is_top && !self.top_level_indices.is_empty() {
            self.selected = Some(self.layout[self.top_level_indices[0]].node_index);
        }

        // Rebuild tree entries to match
        self.rebuild_tree_entries();
    }

    /// Recursively squarify children into nested rects (depth > 0 only).
    /// These are non-navigable nested blocks for visual context.
    fn layout_recursive(&mut self, node: usize, x: f64, y: f64, w: f64, h: f64, depth: usize) {
        if w < 3.0 || h < 2.0 || depth > 8 {
            return;
        }

        let children = self.tree.children_sorted_by_size(node);
        if children.is_empty() {
            return;
        }

        let items: Vec<(usize, u64)> = children
            .iter()
            .map(|&c| (c, self.tree.node(c).size))
            .collect();

        let rects = squarify(&items, x, y, w, h);

        for rect in &rects {
            self.layout.push(rect.clone());

            let child_node = self.tree.node(rect.node_index);
            if child_node.kind == NodeKind::Directory && !child_node.children.is_empty() {
                let inset = 1.0;
                let inner_x = rect.x + inset;
                let inner_y = rect.y + inset;
                let inner_w = rect.w - inset * 2.0;
                let inner_h = rect.h - inset * 2.0;
                if inner_w > 3.0 && inner_h > 2.0 {
                    self.layout_recursive(rect.node_index, inner_x, inner_y, inner_w, inner_h, depth + 1);
                }
            }
        }
    }

    pub fn force_layout_update(&mut self) {
        self.layout_dirty = true;
    }

    pub fn selected_node(&self) -> Option<usize> {
        self.selected
    }

    pub fn zoom_in(&mut self) {
        if let Some(sel) = self.active_selected_node() {
            let node = self.tree.node(sel);
            if node.kind == NodeKind::Directory {
                self.zoom_root = sel;
                self.selected = None;
                self.expanded.clear();
                self.tree_entries.clear(); // triggers collapse-all on rebuild
                self.layout_dirty = true;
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
            self.expanded.clear();
            self.tree_entries.clear(); // triggers collapse-all on rebuild
            self.layout_dirty = true;
        }
    }

    pub fn zoom_to_breadcrumb(&mut self, n: usize) {
        let crumbs = self.breadcrumbs();
        if n > 0 && n <= crumbs.len() {
            let target = crumbs[n - 1];
            if target != self.zoom_root {
                self.selected = Some(self.zoom_root);
                self.zoom_root = target;
                self.layout_dirty = true;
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
        if let Some(sel) = self.active_selected_node() {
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
        } else if let Some(sel) = self.active_selected_node() {
            vec![sel]
        } else {
            Vec::new()
        }
    }

    /// Navigate selection between top-level blocks only.
    pub fn move_selection(&mut self, dx: i32, dy: i32) {
        if self.top_level_indices.is_empty() {
            return;
        }

        // Get top-level rects only
        let top_rects: Vec<&LayoutRect> = self.top_level_indices
            .iter()
            .map(|&i| &self.layout[i])
            .collect();

        let current_rect = self.selected.and_then(|sel| {
            top_rects.iter().find(|r| r.node_index == sel).copied()
        });

        let Some(cur) = current_rect else {
            self.selected = Some(top_rects[0].node_index);
            return;
        };

        let cx = cur.x + cur.w / 2.0;
        let cy = cur.y + cur.h / 2.0;

        let mut best: Option<(f64, usize)> = None;

        for rect in &top_rects {
            if rect.node_index == cur.node_index {
                continue;
            }

            let rx = rect.x + rect.w / 2.0;
            let ry = rect.y + rect.h / 2.0;

            let ddx = rx - cx;
            let ddy = ry - cy;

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
            self.sync_tree_cursor_to_selected();
        }
    }

    /// Rebuild the flattened tree entry list for the tree panel.
    pub fn rebuild_tree_entries(&mut self) {
        self.tree_entries.clear();
        Self::collect_tree_entries_expanded(
            &self.tree, &self.expanded, self.zoom_root, 0, &mut self.tree_entries, 2000,
        );
        self.sync_tree_cursor_to_selected();
    }

    fn collect_tree_entries_expanded(
        tree: &FileTree,
        expanded: &HashSet<usize>,
        node: usize,
        depth: usize,
        entries: &mut Vec<(usize, usize)>,
        max: usize,
    ) {
        if entries.len() >= max {
            return;
        }
        let children = tree.children_sorted_by_size(node);
        for &child in &children {
            if entries.len() >= max {
                break;
            }
            entries.push((child, depth));
            // Only recurse into directories that are explicitly expanded
            if tree.node(child).kind == NodeKind::Directory
                && expanded.contains(&child)
                && depth < 20
            {
                Self::collect_tree_entries_expanded(tree, expanded, child, depth + 1, entries, max);
            }
        }
    }

    /// Toggle expand state for the directory at (or containing) the tree cursor.
    pub fn toggle_collapse(&mut self) {
        let node_idx = match self.tree_entries.get(self.tree_cursor) {
            Some(&(n, _)) => n,
            None => return,
        };

        let target = if self.tree.node(node_idx).kind == NodeKind::Directory {
            node_idx
        } else {
            match self.tree.node(node_idx).parent {
                Some(p) if p != self.zoom_root => p,
                _ => return,
            }
        };

        if self.expanded.contains(&target) {
            self.expanded.remove(&target);
        } else {
            self.expanded.insert(target);
        }

        self.rebuild_tree_entries();
    }

    /// Recursively expand or collapse a directory and all its subdirectories.
    /// If collapsed: expand it and all descendant directories.
    /// If expanded: collapse it and all descendants.
    pub fn toggle_collapse_recursive(&mut self) {
        let node_idx = match self.tree_entries.get(self.tree_cursor) {
            Some(&(n, _)) => n,
            None => return,
        };

        let target = if self.tree.node(node_idx).kind == NodeKind::Directory {
            node_idx
        } else {
            match self.tree.node(node_idx).parent {
                Some(p) if p != self.zoom_root => p,
                _ => return,
            }
        };

        if self.expanded.contains(&target) {
            // Collapse: remove target and all descendants from expanded
            self.remove_expanded_recursive(target);
        } else {
            // Expand: add target and all descendant dirs to expanded
            self.add_expanded_recursive(target);
        }

        self.rebuild_tree_entries();
    }

    fn add_expanded_recursive(&mut self, node: usize) {
        if self.tree.node(node).kind != NodeKind::Directory {
            return;
        }
        self.expanded.insert(node);
        let children: Vec<usize> = self.tree.node(node).children.clone();
        for child in children {
            self.add_expanded_recursive(child);
        }
    }

    fn remove_expanded_recursive(&mut self, node: usize) {
        self.expanded.remove(&node);
        let children: Vec<usize> = self.tree.node(node).children.clone();
        for child in children {
            if self.expanded.contains(&child) {
                self.remove_expanded_recursive(child);
            }
        }
    }

    /// Sync tree_cursor to point at the currently selected node.
    fn sync_tree_cursor_to_selected(&mut self) {
        if let Some(sel) = self.selected {
            if let Some(pos) = self.tree_entries.iter().position(|&(n, _)| n == sel) {
                self.tree_cursor = pos;
            }
        }
    }

    /// Move the tree panel cursor up/down.
    pub fn move_tree_cursor(&mut self, delta: i32) {
        if self.tree_entries.is_empty() {
            return;
        }
        let new_pos = (self.tree_cursor as i32 + delta)
            .max(0)
            .min(self.tree_entries.len() as i32 - 1) as usize;
        self.tree_cursor = new_pos;
        self.selected = Some(self.tree_entries[new_pos].0);
    }

    /// Toggle between directory tree and file type breakdown views.
    pub fn toggle_tree_view_mode(&mut self) {
        self.tree_view_mode = match self.tree_view_mode {
            TreeViewMode::Directory => TreeViewMode::FileTypes,
            TreeViewMode::FileTypes => TreeViewMode::Directory,
        };
        if self.tree_view_mode == TreeViewMode::FileTypes {
            self.rebuild_type_entries();
        }
    }

    /// Build the file type breakdown from all files under zoom_root.
    pub fn rebuild_type_entries(&mut self) {
        use std::collections::BTreeMap;

        // Collect all files under zoom_root grouped by category
        let mut categories: BTreeMap<&'static str, Vec<usize>> = BTreeMap::new();
        self.collect_files_by_type(self.zoom_root, &mut categories);

        // Sort files within each category by size descending
        for files in categories.values_mut() {
            files.sort_by(|&a, &b| self.tree.node(b).size.cmp(&self.tree.node(a).size));
        }

        // Sort categories by total size descending
        let mut sorted_cats: Vec<(&'static str, Vec<usize>)> = categories.into_iter().collect();
        sorted_cats.sort_by(|a, b| {
            let size_a: u64 = a.1.iter().map(|&n| self.tree.node(n).size).sum();
            let size_b: u64 = b.1.iter().map(|&n| self.tree.node(n).size).sum();
            size_b.cmp(&size_a)
        });

        // Build flat entry list
        self.type_entries.clear();
        for (label, files) in &sorted_cats {
            let total_size: u64 = files.iter().map(|&n| self.tree.node(n).size).sum();
            let is_expanded = self.expanded_categories.contains(*label);
            self.type_entries.push(TypeEntry::Category {
                label: label.to_string(),
                total_size,
                file_count: files.len(),
                expanded: is_expanded,
            });
            if is_expanded {
                for &node_index in files {
                    self.type_entries.push(TypeEntry::File { node_index });
                }
            }
        }

        // Clamp cursor
        if self.type_cursor >= self.type_entries.len() && !self.type_entries.is_empty() {
            self.type_cursor = 0;
        }
    }

    fn collect_files_by_type<'a>(&'a self, node: usize, categories: &mut std::collections::BTreeMap<&'static str, Vec<usize>>) {
        let n = self.tree.node(node);
        match n.kind {
            NodeKind::File => {
                let name = n.name.to_string_lossy();
                let cat = file_type_category(&name);
                categories.entry(cat).or_default().push(node);
            }
            NodeKind::Directory => {
                for &child in &n.children {
                    self.collect_files_by_type(child, categories);
                }
            }
            NodeKind::Symlink => {}
        }
    }

    /// Move cursor in the type view.
    pub fn move_type_cursor(&mut self, delta: i32) {
        if self.type_entries.is_empty() {
            return;
        }
        let new_pos = (self.type_cursor as i32 + delta)
            .max(0)
            .min(self.type_entries.len() as i32 - 1) as usize;
        self.type_cursor = new_pos;
    }

    /// Toggle expand on the current category in type view.
    pub fn toggle_type_category(&mut self) {
        let label = match self.type_entries.get(self.type_cursor) {
            Some(TypeEntry::Category { label, .. }) => label.clone(),
            Some(TypeEntry::File { node_index }) => {
                // Find the category this file belongs to
                let name = self.tree.node(*node_index).name.to_string_lossy().to_string();
                file_type_category(&name).to_string()
            }
            None => return,
        };

        if self.expanded_categories.contains(&label) {
            self.expanded_categories.remove(&label);
        } else {
            self.expanded_categories.insert(label);
        }
        self.rebuild_type_entries();
    }

    /// Get the currently selected node, considering active pane.
    pub fn active_selected_node(&self) -> Option<usize> {
        match self.active_pane {
            ActivePane::Treemap => self.selected,
            ActivePane::TreePanel => {
                match self.tree_view_mode {
                    TreeViewMode::Directory => {
                        self.tree_entries.get(self.tree_cursor).map(|&(n, _)| n)
                    }
                    TreeViewMode::FileTypes => {
                        match self.type_entries.get(self.type_cursor) {
                            Some(TypeEntry::File { node_index }) => Some(*node_index),
                            _ => None,
                        }
                    }
                }
            }
        }
    }

    /// Handle a mouse click at terminal coordinates (col, row).
    /// Returns true if the click was handled.
    pub fn handle_mouse_click(&mut self, col: u16, row: u16) -> bool {
        // Check tree panel first (if visible)
        if let Some((px, py, pw, ph)) = self.tree_panel_area {
            if col >= px && col < px + pw && row >= py && row < py + ph {
                self.active_pane = ActivePane::TreePanel;
                // Row 0 is the title, entries start at row 1
                let entry_row = (row - py).saturating_sub(1) as usize;
                let index = self.tree_scroll_offset + entry_row;
                if index < self.tree_entries.len() {
                    self.tree_cursor = index;
                    self.selected = Some(self.tree_entries[index].0);
                }
                return true;
            }
        }

        // Check treemap
        if let Some((tx, ty, tw, th)) = self.treemap_area {
            if col >= tx && col < tx + tw && row >= ty && row < ty + th {
                self.active_pane = ActivePane::Treemap;
                // Convert terminal coords to half-block pixel coords
                let pixel_x = (col - tx) as f64;
                let pixel_y = ((row - ty) as f64) * 2.0;

                // Find which top-level rect contains this point
                for &idx in &self.top_level_indices {
                    let rect = &self.layout[idx];
                    if pixel_x >= rect.x && pixel_x < rect.x + rect.w
                        && pixel_y >= rect.y && pixel_y < rect.y + rect.h
                    {
                        self.selected = Some(rect.node_index);
                        self.sync_tree_cursor_to_selected();
                        return true;
                    }
                }
                return true;
            }
        }

        false
    }

    /// Handle a mouse double-click — open/zoom the clicked item.
    pub fn handle_mouse_double_click(&mut self, col: u16, row: u16) -> bool {
        // First do a single-click select
        if !self.handle_mouse_click(col, row) {
            return false;
        }
        // Then zoom in if directory, or signal open if file
        if let Some(sel) = self.active_selected_node() {
            if self.tree.node(sel).kind == NodeKind::Directory {
                self.selected = Some(sel);
                self.zoom_in();
                return true;
            }
        }
        // Return true to signal "open file" to the caller
        true
    }
}
