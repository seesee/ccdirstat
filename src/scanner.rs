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
    pub modified: Option<u64>,  // seconds since UNIX epoch
    pub readonly: bool,
}

#[derive(Debug)]
pub enum ScanMessage {
    Entry(ScanEntry),
    Error(String),
    Done,
}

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

/// Returns true if the path or any of its ancestors (relative to root) matches an exclude pattern.
fn is_excluded(path: &std::path::Path, root: &std::path::Path, exclude_patterns: &[String]) -> bool {
    if let Ok(relative) = path.strip_prefix(root) {
        let mut current = root.to_path_buf();
        for component in relative.components() {
            current.push(component);
            if platform::matches_exclude_pattern(&current, exclude_patterns) {
                return true;
            }
        }
    }
    false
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
        .sort(false);

    if let Some(depth) = max_depth {
        walker = walker.max_depth(depth);
    }

    for entry in walker {
        match entry {
            Ok(entry) => {
                let path = entry.path();

                if path == root {
                    continue;
                }

                if platform::should_skip(&path) {
                    continue;
                }

                if is_excluded(&path, &root, exclude_patterns) {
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

                let (modified, readonly) = entry.metadata().map(|m| {
                    let mtime = m.modified().ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs());
                    let ro = m.permissions().readonly();
                    (mtime, ro)
                }).unwrap_or((None, false));

                let scan_entry = ScanEntry {
                    path,
                    size,
                    is_dir,
                    is_symlink,
                    depth: entry.depth(),
                    modified,
                    readonly,
                };

                if tx.send(ScanMessage::Entry(scan_entry)).is_err() {
                    return;
                }
            }
            Err(e) => {
                let _ = tx.send(ScanMessage::Error(e.to_string()));
            }
        }
    }
}
