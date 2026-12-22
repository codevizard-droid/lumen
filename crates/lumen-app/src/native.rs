// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Native desktop integration for the Slint shell (Stage 7).
//!
//! Opening files/folders, revealing items in the system file manager, desktop
//! notifications and the native folder picker. Everything here is
//! cross-platform without a WebView: `open`/`explorer`/`Finder`, the freedesktop
//! notification service / WinRT toasts, and the XDG portal / COM / Cocoa file
//! dialogs via `rfd`.

use std::path::{Path, PathBuf};

/// Directory that contains `path` (or the directory itself) for reveal-in-file-manager.
pub fn reveal_dir(path: &Path) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err("Path is empty".to_string());
    }
    if !path.exists() {
        return Err(format!("File no longer exists: {}", path.display()));
    }
    if path.is_dir() {
        Ok(path.to_path_buf())
    } else {
        path.parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .ok_or_else(|| format!("Cannot reveal {} because it has no parent folder", path.display()))
    }
}

/// Open a downloaded file (or folder) with the system's default application.
pub fn open_path(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("Path is empty".to_string());
    }
    if !path.exists() {
        return Err(format!("File no longer exists: {}", path.display()));
    }
    open::that_detached(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))
}

/// Open the download folder, creating it first when needed.
pub fn open_download_folder(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    open::that_detached(dir)
        .map_err(|error| format!("Could not open folder {}: {error}", dir.display()))
}

/// Reveal a file (selected when the platform supports it) or folder in the
/// system file manager.
pub fn reveal_path(path: &Path) -> Result<(), String> {
    let dir = reveal_dir(path)?;
    #[cfg(target_os = "windows")]
    {
        // `explorer /select,<path>` highlights the file; for folders we just
        // open the folder itself.
        let mut command = std::process::Command::new("explorer");
        if path.is_file() {
            command.arg(format!("/select,{}", path.display()));
        } else {
            command.arg(&dir);
        }
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Could not open File Explorer: {error}"))
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Could not reveal in Finder: {error}"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        // The freedesktop FileManager1 interface lets compliant file managers
        // select the exact file; fall back to opening its folder.
        if path.is_file() {
            if let Some(uri) = file_uri(path) {
                let shown = std::process::Command::new("dbus-send")
                    .args([
                        "--session",
                        "--type=method_call",
                        "--dest=org.freedesktop.FileManager1",
                        "/org/freedesktop/FileManager1",
                        "org.freedesktop.FileManager1.ShowItems",
                        &format!("array:string:{uri}"),
                        "string:",
                    ])
                    .status()
                    .map(|status| status.success())
                    .unwrap_or(false);
                if shown {
                    return Ok(());
                }
            }
        }
        open::that_detached(&dir)
            .map_err(|error| format!("Could not open folder {}: {error}", dir.display()))
    }
}

/// Minimal `file://` URI conversion for the freedesktop FileManager1 call.
pub fn file_uri(path: &Path) -> Option<String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    let bytes = absolute.to_str()?.as_bytes();
    let mut uri = String::from("file://");
    for &byte in bytes {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'.' | b'_' | b'~' => {
                uri.push(byte as char);
            }
            other => uri.push_str(&format!("%{other:02X}")),
        }
    }
    Some(uri)
}

/// Show a native desktop notification. Failures are intentionally swallowed:
/// the in-app toast remains the authoritative feedback when no notification
/// service is available.
pub fn notify(title: &str, body: &str) {
    #[cfg(target_os = "linux")]
    {
        use notify_rust::{Notification, Timeout};
        let _ = Notification::new()
            .summary(title)
            .body(body)
            .appname("Lumen")
            .icon("lumen")
            .timeout(Timeout::Milliseconds(6000))
            .show();
    }
    #[cfg(target_os = "windows")]
    {
        use notify_rust::{Notification, Timeout};
        let _ = Notification::new()
            .summary(title)
            .body(body)
            .app_id("com.lumen.search")
            .timeout(Timeout::Milliseconds(6000))
            .show();
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (title, body);
    }
}

/// Native folder picker. Returns `None` when the user cancels or the platform
/// portal is unavailable.
pub async fn pick_folder(start: &Path, title: &str) -> Option<PathBuf> {
    let mut dialog = rfd::AsyncFileDialog::new().set_title(title);
    if start.is_dir() {
        dialog = dialog.set_directory(start);
    }
    dialog
        .pick_folder()
        .await
        .map(|handle| handle.path().to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("lumen-native-{label}-{stamp}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reveal_target_resolves_files_dirs_and_missing_paths() {
        let dir = temp_dir("reveal");
        let file = dir.join("archive.zip");
        std::fs::write(&file, b"zip").unwrap();
        assert_eq!(reveal_dir(&file).unwrap(), dir);
        assert_eq!(reveal_dir(&dir).unwrap(), dir);
        assert!(reveal_dir(&dir.join("missing")).is_err());
        assert!(reveal_dir(Path::new("")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn file_uri_percent_encodes_spaces_and_unicode() {
        let uri = file_uri(Path::new("/tmp/My Files/тест.zip")).unwrap();
        assert_eq!(
            uri,
            "file:///tmp/My%20Files/%D1%82%D0%B5%D1%81%D1%82.zip"
        );
    }

    #[test]
    fn open_path_rejects_missing_files() {
        let dir = temp_dir("open");
        let missing = dir.join("nope.bin");
        let error = open_path(&missing).unwrap_err();
        assert!(error.contains("no longer exists") || error.contains("does not exist"));
        assert!(open_path(Path::new("")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
