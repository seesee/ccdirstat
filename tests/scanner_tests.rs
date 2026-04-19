use std::fs;
#[cfg(unix)]
use std::os::unix::fs as unix_fs;
use tempfile::TempDir;
use ccdirstat::scanner::{spawn_scanner, ScanMessage};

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
            ScanMessage::Batch(batch) => entries.extend(batch),
            ScanMessage::Done => break,
            ScanMessage::Error(_) => {}
        }
    }

    let file_entries: Vec<_> = entries.iter().filter(|e| !e.is_dir).collect();
    let dir_entries: Vec<_> = entries.iter().filter(|e| e.is_dir).collect();

    assert!(file_entries.len() >= 3, "Expected at least 3 files, got {}", file_entries.len());
    assert!(dir_entries.len() >= 1, "Expected at least 1 dir, got {}", dir_entries.len());

    let file1: Vec<_> = entries
        .iter()
        .filter(|e| e.path.file_name().map(|n| n == "file1.txt").unwrap_or(false))
        .collect();
    assert_eq!(file1.len(), 1);
    assert_eq!(file1[0].size, 5);
}

#[test]
fn test_scanner_respects_exclude() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::create_dir(root.join("node_modules")).unwrap();
    fs::write(root.join("node_modules/pkg.json"), "{}").unwrap();
    fs::write(root.join("keep.txt"), "keep").unwrap();

    let rx = spawn_scanner(root.to_path_buf(), vec!["node_modules".to_string()], None);

    let mut entries = Vec::new();
    for msg in rx {
        match msg {
            ScanMessage::Batch(batch) => entries.extend(batch),
            ScanMessage::Done => break,
            ScanMessage::Error(_) => {}
        }
    }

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

    let rx = spawn_scanner(root.to_path_buf(), vec![], Some(2));

    let mut entries = Vec::new();
    for msg in rx {
        match msg {
            ScanMessage::Batch(batch) => entries.extend(batch),
            ScanMessage::Done => break,
            ScanMessage::Error(_) => {}
        }
    }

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

    // Create a real file with known content
    fs::write(root.join("real_file.txt"), "x".repeat(1000)).unwrap();

    // Create a symlink pointing to it
    unix_fs::symlink(root.join("real_file.txt"), root.join("link_to_file.txt")).unwrap();

    // Create a symlink to a directory
    fs::create_dir(root.join("real_dir")).unwrap();
    fs::write(root.join("real_dir/inner.txt"), "y".repeat(500)).unwrap();
    unix_fs::symlink(root.join("real_dir"), root.join("link_to_dir")).unwrap();

    let rx = spawn_scanner(root.to_path_buf(), vec![], None);

    let mut entries = Vec::new();
    for msg in rx {
        match msg {
            ScanMessage::Batch(batch) => entries.extend(batch),
            ScanMessage::Done => break,
            ScanMessage::Error(_) => {}
        }
    }

    // The real file should have size 1000
    let real_file: Vec<_> = entries.iter()
        .filter(|e| e.path.file_name().map(|n| n == "real_file.txt").unwrap_or(false))
        .collect();
    assert_eq!(real_file.len(), 1);
    assert_eq!(real_file[0].size, 1000, "Real file should report actual size");

    // The file symlink should have size 0 and be flagged as symlink
    let link_file: Vec<_> = entries.iter()
        .filter(|e| e.path.file_name().map(|n| n == "link_to_file.txt").unwrap_or(false))
        .collect();
    assert_eq!(link_file.len(), 1);
    assert!(link_file[0].is_symlink, "File symlink should be flagged as symlink");
    assert_eq!(link_file[0].size, 0, "File symlink should have zero size to avoid double-counting");

    // The dir symlink should have size 0 and not cause traversal of its contents
    let link_dir: Vec<_> = entries.iter()
        .filter(|e| e.path.file_name().map(|n| n == "link_to_dir").unwrap_or(false))
        .collect();
    assert_eq!(link_dir.len(), 1);
    assert!(link_dir[0].is_symlink, "Dir symlink should be flagged as symlink");
    assert_eq!(link_dir[0].size, 0, "Dir symlink should have zero size");

    // Nothing inside the symlinked directory should appear (no follow)
    let inner_via_link: Vec<_> = entries.iter()
        .filter(|e| e.path.to_string_lossy().contains("link_to_dir/"))
        .collect();
    assert!(inner_via_link.is_empty(), "Should not traverse into symlinked directory");

    // Total size should be 1000 (real_file) + 500 (inner.txt) = 1500, NOT 2500+
    let total: u64 = entries.iter().map(|e| e.size).sum();
    assert_eq!(total, 1500, "Total should count each file once, symlinks contribute 0");
}
