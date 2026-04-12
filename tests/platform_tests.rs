use std::path::Path;
use tuidiskstat::platform::{should_skip, should_exclude_from_size};

#[test]
fn test_skip_proc() {
    if cfg!(target_os = "linux") {
        assert!(should_skip(Path::new("/proc")));
        assert!(should_skip(Path::new("/sys")));
    }
}

#[test]
fn test_dont_skip_normal_dirs() {
    assert!(!should_skip(Path::new("/home/user/documents")));
    assert!(!should_skip(Path::new("/tmp/mydir")));
}

#[test]
fn test_exclude_ds_store_from_size() {
    if cfg!(target_os = "macos") {
        assert!(should_exclude_from_size(Path::new("/some/dir/.DS_Store")));
    }
}

#[test]
fn test_dont_exclude_normal_files() {
    assert!(!should_exclude_from_size(Path::new("/some/dir/file.txt")));
}

#[test]
fn test_glob_exclude_patterns() {
    use tuidiskstat::platform::matches_exclude_pattern;

    assert!(matches_exclude_pattern(
        Path::new("/home/user/node_modules"),
        &["node_modules".to_string()]
    ));
    assert!(!matches_exclude_pattern(
        Path::new("/home/user/src"),
        &["node_modules".to_string()]
    ));
}
