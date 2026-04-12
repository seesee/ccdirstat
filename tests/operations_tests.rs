use std::fs;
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
    // Skip in CI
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
