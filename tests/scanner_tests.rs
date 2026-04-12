use std::fs;
use tempfile::TempDir;
use tuidiskstat::scanner::{spawn_scanner, ScanMessage};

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
            ScanMessage::Entry(e) => entries.push(e),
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
            ScanMessage::Entry(e) => entries.push(e),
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
