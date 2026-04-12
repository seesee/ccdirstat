use std::path::{Path, PathBuf};

pub fn trash_items(paths: &[PathBuf]) -> Result<(), String> {
    for path in paths {
        trash::delete(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn permanent_delete(paths: &[PathBuf]) -> Result<(), String> {
    for path in paths {
        if path.is_dir() {
            std::fs::remove_dir_all(path).map_err(|e| e.to_string())?;
        } else {
            std::fs::remove_file(path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn move_items(paths: &[PathBuf], dest: &Path) -> Result<(), String> {
    for path in paths {
        let file_name = path
            .file_name()
            .ok_or_else(|| "Invalid file name".to_string())?;
        let target = dest.join(file_name);
        std::fs::rename(path, &target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn copy_path_to_clipboard(path: &Path) {
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        let _ = clipboard.set_text(path.to_string_lossy().to_string());
    }
}
