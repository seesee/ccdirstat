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
///
/// jwalk parallelises directory reads across a thread pool internally.
/// We batch entries before sending to reduce channel contention.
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

    let mut batch = Vec::with_capacity(512);

    for entry in walker {
        match entry {
            Ok(entry) => {
                let path = entry.path();

                if path == root {
                    continue;
                }

                // Platform skip (e.g. /proc, /sys)
                if platform::should_skip(&path) {
                    continue;
                }

                // User exclude patterns — check just filename for speed.
                // Excluded directories won't have their children walked since
                // jwalk yields dirs before descending, and we skip the dir entry,
                // but jwalk may still descend. For full suppression, we also
                // check if any ancestor component matches.
                if !exclude_patterns.is_empty()
                    && is_excluded_fast(&path, &root, exclude_patterns)
                {
                    continue;
                }

                let file_type = entry.file_type();
                let is_dir = file_type.is_dir();
                let is_symlink = file_type.is_symlink();

                // Get metadata once — jwalk caches it from the readdir call
                let meta = entry.metadata().ok();

                let size = if is_dir || is_symlink {
                    0
                } else if platform::should_exclude_from_size(&path) {
                    0
                } else {
                    meta.as_ref().map(|m| m.len()).unwrap_or(0)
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

    // Flush remaining
    if !batch.is_empty() {
        let _ = tx.send(ScanMessage::Batch(batch));
    }
}

/// Fast exclude check: test each path component against the patterns.
/// Much faster than the old approach of building full PathBufs per component.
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
