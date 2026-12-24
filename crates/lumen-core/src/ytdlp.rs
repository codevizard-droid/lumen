// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Optional `yt-dlp` integration (CLI, no bundled dependency).
//!
//! Lumen's resolver only offers direct file links. Many media pages (YouTube,
//! Vimeo, SoundCloud, …) are not direct files, but `yt-dlp` can resolve and
//! download them. When the binary is available on PATH (or next to
//! `lumen.exe`, or pointed at by `LUMEN_YTDLP`), Lumen:
//!
//! * keeps such media-page links in web search results, and
//! * uses `yt-dlp` as a download engine when an HTTP transfer returns an HTML
//!   page instead of a file.
//!
//! Everything here degrades gracefully: without `yt-dlp` installed the
//! behaviour is exactly the old direct-HTTP downloader.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::downloader::{CANCEL, PAUSE};

/// Hosts whose pages `yt-dlp` is known to handle and which we allow into web
/// search results as downloadable media.
const MEDIA_HOSTS: &[&str] = &[
    "youtube.com",
    "youtu.be",
    "vimeo.com",
    "soundcloud.com",
    "bandcamp.com",
    "twitch.tv",
    "dailymotion.com",
    "tiktok.com",
    "instagram.com",
    "twitter.com",
    "x.com",
    "facebook.com",
    "reddit.com",
    "streamable.com",
    "odysee.com",
    "rumble.com",
    "bitchute.com",
];

static CONFIGURED_PATH: std::sync::OnceLock<std::sync::RwLock<Option<PathBuf>>> =
    std::sync::OnceLock::new();

/// Set an explicit executable path from Settings (empty clears it).
pub fn set_configured_path(path: Option<PathBuf>) {
    let lock = CONFIGURED_PATH.get_or_init(|| std::sync::RwLock::new(None));
    if let Ok(mut guard) = lock.write() {
        *guard = path.filter(|p| p.is_file());
    }
}

fn configured_path() -> Option<PathBuf> {
    CONFIGURED_PATH
        .get()
        .and_then(|lock| lock.read().ok().and_then(|guard| guard.clone()))
}

/// Locate a `yt-dlp` executable: explicit env override, Settings path, app
/// sidecar, managed tools directory, then PATH.
pub fn find_binary() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("LUMEN_YTDLP") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(path) = configured_path() {
        return Some(path);
    }

    let exe_name = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            let sidecar = dir.join(exe_name);
            if sidecar.is_file() {
                return Some(sidecar);
            }
        }
    }

    // Optional managed copy installed by Lumen (Settings → tools).
    let managed = crate::recipes::default_data_dir().join("tools").join(exe_name);
    if managed.is_file() {
        return Some(managed);
    }

    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn is_available() -> bool {
    find_binary().is_some()
}

/// Whether the URL is a media page on a host that `yt-dlp` supports.
pub fn supports_url(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host = host.trim_start_matches("www.");
    MEDIA_HOSTS
        .iter()
        .any(|media_host| host == *media_host || host.ends_with(&format!(".{media_host}")))
}

/// Media pages are audio or video by host.
pub fn category_for_url(url: &str) -> &'static str {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return "video";
    };
    let host = parsed.host_str().unwrap_or("").trim_start_matches("www.");
    if host == "soundcloud.com" || host.ends_with(".soundcloud.com") || host == "bandcamp.com" {
        "audio"
    } else {
        "video"
    }
}

/// Parse one stdout/stderr line from a `yt-dlp` run started with
/// `PROGRESS_TEMPLATE`. Returns `(downloaded, total, speed)` in bytes and
/// bytes/second. `NA`/`None` values become zero.
pub fn parse_progress_line(line: &str) -> Option<(u64, u64, f64)> {
    let payload = line.strip_prefix("progress|")?;
    let mut parts = payload.split('|');
    let downloaded = parts.next()?.trim().parse::<u64>().ok()?;
    let total = parts.next().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
    let speed = parts
        .next()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or(0.0);
    Some((downloaded, total, speed))
}

pub fn parse_file_line(line: &str) -> Option<PathBuf> {
    line.strip_prefix("file|")
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

const PROGRESS_TEMPLATE: &str =
    "download:progress|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.speed)s";

/// Download media from a page URL into `dest_dir`.
///
/// The file is staged in a hidden directory inside `dest_dir`, then moved to
/// its final location with a collision-safe name. `control` is the same
/// `RUN`/`PAUSE`/`CANCEL` flag the HTTP engine uses. `progress` is called
/// from the reader loop with `(downloaded, total, speed)`.
pub async fn fetch(
    url: &str,
    dest_dir: &Path,
    control: &Arc<AtomicU8>,
    progress: impl Fn(u64, u64, f64) + Send + Sync,
) -> Result<PathBuf, String> {
    let binary = find_binary().ok_or_else(|| "yt-dlp is not installed".to_string())?;
    tokio::fs::create_dir_all(dest_dir)
        .await
        .map_err(|error| error.to_string())?;

    let staging = dest_dir.join(format!(".ytdlp-{}", uuid::Uuid::new_v4()));
    tokio::fs::create_dir_all(&staging)
        .await
        .map_err(|error| error.to_string())?;

    let result = fetch_into(&binary, url, &staging, dest_dir, control, progress).await;
    // The staging directory only holds the in-progress file. Once the file
    // was moved out it is empty; on failure/cancel it is discarded.
    let _ = tokio::fs::remove_dir_all(&staging).await;
    result
}

async fn fetch_into(
    binary: &Path,
    url: &str,
    staging: &Path,
    dest_dir: &Path,
    control: &Arc<AtomicU8>,
    progress: impl Fn(u64, u64, f64) + Send + Sync,
) -> Result<PathBuf, String> {
    let output_template = staging.join("%(title).120s.%(ext)s");
    let mut command = Command::new(binary);
    command
        .arg("--no-playlist")
        .arg("--no-warnings")
        .arg("--newline")
        .arg("--no-simulate")
        .arg("--progress-template")
        .arg(PROGRESS_TEMPLATE)
        .arg("--print")
        .arg("after_move:file|%(filepath)s")
        .arg("-o")
        .arg(&output_template)
        .arg("--")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let stdout = child.stdout.take().ok_or("yt-dlp stdout unavailable")?;
    let stderr = child.stderr.take().ok_or("yt-dlp stderr unavailable")?;

    // Forward stdout and stderr lines through one channel so progress is
    // parsed from either stream and the last lines are kept for errors.
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let stdout_tx = tx.clone();
    let stdout_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let _ = stdout_tx.send(line);
        }
    });
    let stderr_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let _ = tx.send(line);
        }
    });

    let mut produced: Option<PathBuf> = None;
    let mut error_tail: Vec<String> = Vec::new();
    let mut ticker = tokio::time::interval(std::time::Duration::from_millis(150));

    let status = loop {
        tokio::select! {
            maybe_line = rx.recv() => {
                if let Some(line) = maybe_line {
                    if let Some((downloaded, total, speed)) = parse_progress_line(&line) {
                        progress(downloaded, total, speed);
                    } else if let Some(path) = parse_file_line(&line) {
                        produced = Some(path);
                    } else if !line.trim().is_empty() {
                        if error_tail.len() >= 8 {
                            error_tail.remove(0);
                        }
                        error_tail.push(line);
                    }
                }
            }
            _ = ticker.tick() => {
                match control.load(Ordering::Relaxed) {
                    CANCEL | PAUSE => {
                        let _ = child.kill().await;
                        let _ = child.wait().await;
                        let _ = stdout_task.await;
                        let _ = stderr_task.await;
                        return Err(if control.load(Ordering::Relaxed) == CANCEL {
                            "cancelled".to_string()
                        } else {
                            "paused".to_string()
                        });
                    }
                    _ => {}
                }
            }
            status = child.wait() => {
                break status.map_err(|error| error.to_string())?;
            }
        }
    };

    let _ = stdout_task.await;
    let _ = stderr_task.await;
    // The final `file|…` line may still be queued after the process exited.
    while let Ok(line) = rx.try_recv() {
        if let Some((downloaded, total, speed)) = parse_progress_line(&line) {
            progress(downloaded, total, speed);
        } else if let Some(path) = parse_file_line(&line) {
            produced = Some(path);
        } else if !line.trim().is_empty() {
            if error_tail.len() >= 8 {
                error_tail.remove(0);
            }
            error_tail.push(line);
        }
    }

    if !status.success() {
        let detail = error_tail.join(" | ");
        return Err(if detail.is_empty() {
            format!("yt-dlp exited with {status}")
        } else {
            format!("yt-dlp failed: {detail}")
        });
    }

    // Some yt-dlp versions print the path only with `--print after_move`; if
    // it is missing, fall back to the single file left in staging.
    let produced = match produced {
        Some(path) if path.is_file() => path,
        _ => find_single_file(staging).await?,
    };

    // Move the file to its destination, keeping its real extension.
    let file_name = produced
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "media".to_string());
    let target = unique_target(dest_dir, &file_name);
    if produced != target {
        tokio::fs::rename(&produced, &target)
            .await
            .map_err(|error| format!("Failed to move downloaded file: {error}"))?;
    }
    Ok(target)
}

fn unique_target(dir: &Path, name: &str) -> PathBuf {
    // Reuse the downloader's collision-safe naming so the file never gets
    // moved on top of an existing download.
    crate::downloader::unique_path(dir, name)
}

async fn find_single_file(dir: &Path) -> Result<PathBuf, String> {
    let mut entries = tokio::fs::read_dir(dir).await.map_err(|e| e.to_string())?;
    while let Some(entry) = entries.next_entry().await.map_err(|e| e.to_string())? {
        let path = entry.path();
        if path.is_file() {
            return Ok(path);
        }
    }
    Err("yt-dlp finished but produced no file".into())
}

/// Whether the URL is a playlist/channel page rather than a single item.
pub fn is_playlist_url(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    let path = parsed.path().to_ascii_lowercase();
    let query = parsed.query().unwrap_or("").to_ascii_lowercase();
    query.split('&').any(|pair| pair.starts_with("list="))
        || path.contains("/playlist")
        || path.contains("/channel/")
        || path.starts_with("/@")
        || path.starts_with("/c/")
        || path.starts_with("/user/")
}

/// Expand a playlist/channel to at most `limit` item URLs via `yt-dlp
/// --flat-playlist` (no media is downloaded here).
pub async fn list_playlist_urls(url: &str, limit: usize) -> Result<Vec<String>, String> {
    let binary = find_binary().ok_or_else(|| "yt-dlp is not installed".to_string())?;
    let mut command = Command::new(binary);
    command
        .arg("--flat-playlist")
        .arg("--playlist-end")
        .arg(limit.max(1).to_string())
        .arg("--no-warnings")
        .arg("--print")
        .arg("%(webpage_url)s")
        .arg("--")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = tokio::time::timeout(std::time::Duration::from_secs(12), command.output())
        .await
        .map_err(|_| "yt-dlp playlist listing timed out".to_string())?
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!("yt-dlp exited with {}", output.status));
    }
    let mut seen = std::collections::HashSet::new();
    let mut urls = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let line = line.trim();
        if !(line.starts_with("http://") || line.starts_with("https://")) {
            continue;
        }
        if seen.insert(line.to_string()) {
            urls.push(line.to_string());
            if urls.len() >= limit.max(1) {
                break;
            }
        }
    }
    Ok(urls)
}

/// Download the official standalone `yt-dlp` release into Lumen's managed
/// tools directory, verifying its SHA-256 against the release checksums.
/// Returns the saved executable path.
pub async fn download_binary() -> Result<PathBuf, String> {
    let asset = if cfg!(windows) {
        "yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else if cfg!(target_arch = "x86_64") {
        "yt-dlp_linux"
    } else if cfg!(target_arch = "aarch64") {
        "yt-dlp_linux_aarch64"
    } else {
        "yt-dlp"
    };
    let exe_name = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    let base = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
    let client = reqwest::Client::builder()
        .user_agent("Lumen")
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|error| error.to_string())?;

    let sums_response = client
        .get(format!("{base}/SHA2-256SUMS"))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !sums_response.status().is_success() {
        return Err(format!("checksum list returned HTTP {}", sums_response.status()));
    }
    let sums = sums_response.text().await.map_err(|error| error.to_string())?;
    let expected = sums
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?.trim_start_matches('*');
            (name == asset).then(|| hash.to_ascii_lowercase())
        })
        .ok_or_else(|| format!("no checksum published for {asset}"))?;

    let response = client
        .get(format!("{base}/{asset}"))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("yt-dlp download returned HTTP {}", response.status()));
    }
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    let actual = {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        hex::encode(hasher.finalize())
    };
    if actual != expected {
        return Err("yt-dlp checksum mismatch; download rejected".to_string());
    }

    let dir = crate::recipes::default_data_dir().join("tools");
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|error| error.to_string())?;
    let target = dir.join(exe_name);
    let tmp = dir.join(format!("{exe_name}.download"));
    tokio::fs::write(&tmp, &bytes)
        .await
        .map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = tokio::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).await;
    }
    tokio::fs::rename(&tmp, &target)
        .await
        .map_err(|error| error.to_string())?;
    Ok(target)
}

/// Human-readable availability for the About dialog / diagnostics.
pub fn status_label() -> String {
    match find_binary() {
        Some(path) => format!("yt-dlp: {}", path.display()),
        None => "yt-dlp: not installed (optional)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_lines() {
        assert_eq!(
            parse_progress_line("progress|1024|4096|512.5"),
            Some((1024, 4096, 512.5))
        );
        assert_eq!(parse_progress_line("progress|NA|NA|NA"), None);
        assert_eq!(parse_progress_line("something else"), None);
    }

    #[test]
    fn parses_file_lines() {
        assert_eq!(
            parse_file_line("file|/tmp/a b.mp4"),
            Some(PathBuf::from("/tmp/a b.mp4"))
        );
        assert_eq!(parse_file_line("file|"), None);
    }

    #[test]
    fn recognises_media_hosts() {
        assert!(supports_url("https://www.youtube.com/watch?v=abc"));
        assert!(supports_url("https://youtu.be/abc"));
        assert!(supports_url("https://soundcloud.com/artist/track"));
        assert!(!supports_url("https://example.com/file.zip"));
        assert!(!supports_url("ftp://youtube.com/watch?v=abc"));
    }

    #[test]
    fn media_host_categories() {
        assert_eq!(category_for_url("https://soundcloud.com/a/b"), "audio");
        assert_eq!(category_for_url("https://youtube.com/watch?v=x"), "video");
    }
}
