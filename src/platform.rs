use std::path::Path;

/// Returns true if this path should be skipped entirely during scanning.
pub fn should_skip(#[allow(unused)] path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        let p = path.to_string_lossy();
        if p == "/proc" || p.starts_with("/proc/")
            || p == "/sys" || p.starts_with("/sys/")
            || p == "/dev" || p.starts_with("/dev/")
        {
            return true;
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(name) = path.file_name() {
            let name_lower = name.to_string_lossy().to_lowercase();
            if name_lower == "system volume information" || name_lower == "$recycle.bin" {
                return true;
            }
        }
    }

    false
}

/// Returns true if this file should be excluded from size calculations.
pub fn should_exclude_from_size(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        if let Some(name) = path.file_name() {
            if name == ".DS_Store" {
                return true;
            }
        }
    }

    let _ = path;
    false
}

/// Returns true if the path matches any of the user-provided exclude patterns.
pub fn matches_exclude_pattern(path: &Path, patterns: &[String]) -> bool {
    if let Some(name) = path.file_name() {
        let name_str = name.to_string_lossy();
        for pattern in patterns {
            if let Ok(pat) = glob::Pattern::new(pattern) {
                if pat.matches(&name_str) {
                    return true;
                }
            }
            if name_str == *pattern {
                return true;
            }
        }
    }
    false
}

/// Open a path in the system's default application.
pub fn open_in_default(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn()?;
    }
    Ok(())
}
