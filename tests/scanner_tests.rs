use std::fs;
#[cfg(unix)]
use std::os::unix::fs as unix_fs;
use tempfile::TempDir;
use ccdirstat::scanner::{spawn_scanner, ScanMessage};

fn collect_entries(root: &std::path::Path, exclude: Vec<String>, max_depth: Option<usize>) -> Vec<ccdirstat::scanner::ScanEntry> {
    let rx = spawn_scanner(root.to_path_buf(), exclude, max_depth);
    let mut entries = Vec::new();
    for msg in rx {
        match msg {
            ScanMessage::Batch(batch) => entries.extend(batch),
            ScanMessage::Done => break,
            ScanMessage::Error(_) => {}
        }
    }
    entries
}

#[test]
fn test_scanner_finds_files() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::write(root.join("file1.txt"), "hello").unwrap();
    fs::write(root.join("file2.txt"), "world!").unwrap();
    fs::create_dir(root.join("subdir")).unwrap();
    fs::write(root.join("subdir/nested.txt"), "nested content").unwrap();

    let entries = collect_entries(root, vec![], None);

    let file_entries: Vec<_> = entries.iter().filter(|e| !e.is_dir).collect();
    let dir_entries: Vec<_> = entries.iter().filter(|e| e.is_dir).collect();

    assert!(file_entries.len() >= 3, "Expected at least 3 files, got {}", file_entries.len());
    assert!(dir_entries.len() >= 1, "Expected at least 1 dir, got {}", dir_entries.len());

    let file1: Vec<_> = entries
        .iter()
        .filter(|e| e.path.file_name().map(|n| n == "file1.txt").unwrap_or(false))
        .collect();
    assert_eq!(file1.len(), 1);
    // Size is disk usage (blocks * 512), not logical size — just check > 0
    assert!(file1[0].size > 0, "File should have non-zero disk usage");
}

#[test]
fn test_scanner_respects_exclude() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::create_dir(root.join("node_modules")).unwrap();
    fs::write(root.join("node_modules/pkg.json"), "{}").unwrap();
    fs::write(root.join("keep.txt"), "keep").unwrap();

    let entries = collect_entries(root, vec!["node_modules".to_string()], None);

    let nm_entries: Vec<_> = entries
        .iter()
        .filter(|e| e.path.to_string_lossy().contains("node_modules"))
        .collect();
    assert!(nm_entries.is_empty(), "node_modules should be excluded");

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

    let entries = collect_entries(root, vec![], Some(2));

    let deep: Vec<_> = entries
        .iter()
        .filter(|e| e.path.file_name().map(|n| n == "deep.txt").unwrap_or(false))
        .collect();
    assert!(deep.is_empty(), "deep.txt at depth 4 should be excluded by max_depth=2");
}

#[cfg(unix)]
#[test]
fn test_symlinks_have_zero_size() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::write(root.join("real_file.txt"), "x".repeat(1000)).unwrap();
    unix_fs::symlink(root.join("real_file.txt"), root.join("link_to_file.txt")).unwrap();

    fs::create_dir(root.join("real_dir")).unwrap();
    fs::write(root.join("real_dir/inner.txt"), "y".repeat(500)).unwrap();
    unix_fs::symlink(root.join("real_dir"), root.join("link_to_dir")).unwrap();

    let entries = collect_entries(root, vec![], None);

    // The real file should have non-zero size
    let real_file: Vec<_> = entries.iter()
        .filter(|e| e.path.file_name().map(|n| n == "real_file.txt").unwrap_or(false))
        .collect();
    assert_eq!(real_file.len(), 1);
    assert!(real_file[0].size > 0, "Real file should report actual disk usage");

    // The file symlink should have size 0 and be flagged as symlink
    let link_file: Vec<_> = entries.iter()
        .filter(|e| e.path.file_name().map(|n| n == "link_to_file.txt").unwrap_or(false))
        .collect();
    assert_eq!(link_file.len(), 1);
    assert!(link_file[0].is_symlink, "File symlink should be flagged as symlink");
    assert_eq!(link_file[0].size, 0, "File symlink should have zero size");

    // The dir symlink should have size 0
    let link_dir: Vec<_> = entries.iter()
        .filter(|e| e.path.file_name().map(|n| n == "link_to_dir").unwrap_or(false))
        .collect();
    assert_eq!(link_dir.len(), 1);
    assert!(link_dir[0].is_symlink, "Dir symlink should be flagged as symlink");
    assert_eq!(link_dir[0].size, 0, "Dir symlink should have zero size");

    // Nothing inside the symlinked directory should appear
    let inner_via_link: Vec<_> = entries.iter()
        .filter(|e| e.path.to_string_lossy().contains("link_to_dir/"))
        .collect();
    assert!(inner_via_link.is_empty(), "Should not traverse into symlinked directory");
}

#[cfg(unix)]
#[test]
fn test_hardlinks_not_double_counted() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    // Create a file
    let original = root.join("original.txt");
    fs::write(&original, "x".repeat(4096)).unwrap();

    // Create a hard link to the same file
    fs::hard_link(&original, root.join("hardlink.txt")).unwrap();

    let entries = collect_entries(root, vec![], None);

    let orig: Vec<_> = entries.iter()
        .filter(|e| e.path.file_name().map(|n| n == "original.txt").unwrap_or(false))
        .collect();
    let link: Vec<_> = entries.iter()
        .filter(|e| e.path.file_name().map(|n| n == "hardlink.txt").unwrap_or(false))
        .collect();

    assert_eq!(orig.len(), 1);
    assert_eq!(link.len(), 1);

    // One should have size, the other should be 0 (deduplicated by inode)
    let total: u64 = orig[0].size + link[0].size;
    let single_size = orig[0].size.max(link[0].size);
    assert_eq!(total, single_size,
        "Hard link should not double-count: orig={}, link={}", orig[0].size, link[0].size);
}
