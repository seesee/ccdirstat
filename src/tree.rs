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
    pub modified: Option<u64>,  // seconds since UNIX epoch
    pub readonly: bool,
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
            modified: None,
            readonly: false,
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
            modified: None,
            readonly: false,
        };
        self.nodes.push(node);
        self.nodes[parent].children.push(index);
        index
    }

    /// Incrementally add size to all ancestors of a node.
    /// Used during scanning to avoid full tree walks.
    pub fn add_size_to_ancestors(&mut self, index: usize, size: u64) {
        let mut current = self.nodes[index].parent;
        while let Some(p) = current {
            self.nodes[p].size += size;
            current = self.nodes[p].parent;
        }
    }

    pub fn propagate_sizes(&mut self) {
        for i in 0..self.nodes.len() {
            if self.nodes[i].kind == NodeKind::Directory {
                self.nodes[i].size = 0;
            }
        }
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

    pub fn find_or_create_child_dir(&mut self, parent: usize, name: OsString) -> usize {
        for &child in &self.nodes[parent].children {
            if self.nodes[child].name == name && self.nodes[child].kind == NodeKind::Directory {
                return child;
            }
        }
        self.add_child(parent, name, NodeKind::Directory, 0)
    }

    pub fn total_size(&self) -> u64 {
        self.nodes[self.root].size
    }

    pub fn children(&self, index: usize) -> &[usize] {
        &self.nodes[index].children
    }
}
