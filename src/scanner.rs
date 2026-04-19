use crate::platform;
use crossbeam_channel::{Receiver, Sender};
use jwalk::WalkDir;
use std::collections::HashSet;
use std::path::PathBuf;
use std::thread;

#[derive(Debug)]
pub struct ScanEntry {
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub depth: usize,
    pub modified: Option<u64>,
    pub readonly: bool,
}

#[derive(Debug)]
pub enum ScanMessage {
    /// A batch of entries for reduced channel overhead.
    Batch(Vec<ScanEntry>),
    Error(String),
    Done,
}

/// Spawn a parallel scanner. Returns a receiver for scan messages.
pub fn spawn_scanner(
    root: PathBuf,
    exclude_patterns: Vec<String>,
    max_depth: Option<usize>,
) -> Receiver<ScanMessage> {
    let (tx, rx) = crossbeam_channel::bounded::<ScanMessage>(64);

    thread::spawn(move || {
        scan_directory(root, &exclude_patterns, max_depth, &tx);
        let _ = tx.send(ScanMessage::Done);
    });

    rx
}

/// Get the actual disk usage for a file.
/// On Unix, uses blocks * 512 to get real disk usage (handles sparse files,
/// APFS clones, compression). Falls back to logical size on other platforms.
#[cfg(unix)]
fn disk_usage(meta: &std::fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    // blocks is in 512-byte units on all Unix platforms
    meta.blocks() * 512
}

#[cfg(not(unix))]
fn disk_usage(meta: &std::fs::Metadata) -> u64 {
    meta.len()
}

/// Get the inode number for deduplicating hard links.
#[cfg(unix)]
fn inode(meta: &std::fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((meta.dev(), meta.ino()))
}

#[cfg(not(unix))]
fn inode(_meta: &std::fs::Metadata) -> Option<(u64, u64)> {
    None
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
        .sort(false)
        .parallelism(jwalk::Parallelism::RayonNewPool(
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4),
        ));

    if let Some(depth) = max_depth {
        walker = walker.max_depth(depth);
    }

    // Track seen inodes to avoid double-counting hard links
    let mut seen_inodes: HashSet<(u64, u64)> = HashSet::new();
    let mut batch = Vec::with_capacity(512);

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

                if !exclude_patterns.is_empty()
                    && is_excluded_fast(&path, &root, exclude_patterns)
                {
                    continue;
                }

                let file_type = entry.file_type();
                let is_dir = file_type.is_dir();
                let is_symlink = file_type.is_symlink();

                let meta = entry.metadata().ok();

                // Deduplicate hard links: if we've seen this inode before,
                // report size as 0 to avoid double-counting.
                let mut is_hardlink_dup = false;
                if let Some(ref m) = meta {
                    if !is_dir && !is_symlink {
                        if let Some(id) = inode(m) {
                            if !seen_inodes.insert(id) {
                                is_hardlink_dup = true;
                            }
                        }
                    }
                }

                let size = if is_dir || is_symlink || is_hardlink_dup {
                    0
                } else if platform::should_exclude_from_size(&path) {
                    0
                } else {
                    meta.as_ref().map(|m| disk_usage(m)).unwrap_or(0)
                };

                let (modified, readonly) = match meta.as_ref() {
                    Some(m) => {
                        let mtime = m
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs());
                        (mtime, m.permissions().readonly())
                    }
                    None => (None, false),
                };

                batch.push(ScanEntry {
                    path,
                    size,
                    is_dir,
                    is_symlink,
                    depth: entry.depth(),
                    modified,
                    readonly,
                });

                if batch.len() >= 512 {
                    let full_batch =
                        std::mem::replace(&mut batch, Vec::with_capacity(512));
                    if tx.send(ScanMessage::Batch(full_batch)).is_err() {
                        return;
                    }
                }
            }
            Err(e) => {
                let _ = tx.send(ScanMessage::Error(e.to_string()));
            }
        }
    }

    if !batch.is_empty() {
        let _ = tx.send(ScanMessage::Batch(batch));
    }
}

/// Fast exclude check: test each path component against the patterns.
fn is_excluded_fast(
    path: &std::path::Path,
    root: &std::path::Path,
    exclude_patterns: &[String],
) -> bool {
    if let Ok(relative) = path.strip_prefix(root) {
        for component in relative.components() {
            let name = component.as_os_str().to_string_lossy();
            for pattern in exclude_patterns {
                if let Ok(pat) = glob::Pattern::new(pattern) {
                    if pat.matches(&name) {
                        return true;
                    }
                }
                if name == *pattern {
                    return true;
                }
            }
        }
    }
    false
}
