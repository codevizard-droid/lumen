// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Optional `gallery-dl` integration (image galleries and collections).
//!
//! `gallery-dl` is the image counterpart of `yt-dlp`: it understands hundreds
//! of image-hosting sites and can list the direct image URLs of a gallery via
//! `--get-urls`. Lumen only invokes the CLI when it is installed; the returned
//! direct URLs then go through Lumen's normal HTTP download engine, so
//! progress, pause/resume, cancellation and AV scanning stay unchanged.
//!
//! Like `yt-dlp`, gallery-dl is not bundled: without the binary the behaviour
//! is identical to plain HTTP/site-specific extraction.

use std::path::PathBuf;
use std::process::Stdio;

const GALLERY_HOSTS: &[&str] = &[
    "pixiv.net",
    "deviantart.com",
    "artstation.com",
    "flickr.com",
    "imgur.com",
    "tumblr.com",
    "instagram.com",
    "twitter.com",
    "x.com",
    "reddit.com",
    "patreon.com",
    "fanbox.cc",
    "kemono.su",
    "coomer.su",
    "danbooru.donmai.us",
    "gelbooru.com",
    "safebooru.org",
    "zerochan.net",
    "konachan.com",
    "yande.re",
    "wallhaven.cc",
    "wallpaperflare.com",
    "wallpapercave.com",
    "alphacoders.com",
    "weibo.com",
    "pinterest.com",
];

static CONFIGURED_PATH: std::sync::OnceLock<std::sync::RwLock<Option<PathBuf>>> =
    std::sync::OnceLock::new();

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

/// Locate `gallery-dl`: explicit env override, Settings path, sidecar beside
/// the app, managed tools directory, PATH.
pub fn find_binary() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("LUMEN_GALLERY_DL") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(path) = configured_path() {
        return Some(path);
    }
    let exe_name = if cfg!(windows) { "gallery-dl.exe" } else { "gallery-dl" };
    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            let sidecar = dir.join(exe_name);
            if sidecar.is_file() {
                return Some(sidecar);
            }
        }
    }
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

/// Whether the URL belongs to an image host that gallery-dl understands.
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
    GALLERY_HOSTS
        .iter()
        .any(|gallery_host| host == *gallery_host || host.ends_with(&format!(".{gallery_host}")))
}

/// Parse `--get-urls` output into unique http(s) URLs.
pub fn parse_url_lines(stdout: &str, limit: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut urls = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if !(line.starts_with("http://") || line.starts_with("https://")) {
            continue;
        }
        if seen.insert(line.to_string()) {
            urls.push(line.to_string());
            if urls.len() >= limit {
                break;
            }
        }
    }
    urls
}

/// Ask gallery-dl for the direct image URLs of `url`, bounded to `limit`.
pub async fn list_urls(url: &str, limit: usize) -> Result<Vec<String>, String> {
    let binary = find_binary().ok_or_else(|| "gallery-dl is not installed".to_string())?;
    let mut command = tokio::process::Command::new(binary);
    command
        .arg("--get-urls")
        .arg("--range")
        .arg(format!("1-{}", limit.max(1)))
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

    let output = tokio::time::timeout(std::time::Duration::from_secs(20), command.output())
        .await
        .map_err(|_| "gallery-dl timed out".to_string())?
        .map_err(|error| error.to_string())?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("");
        return Err(if detail.is_empty() {
            format!("gallery-dl exited with {}", output.status)
        } else {
            format!("gallery-dl failed: {detail}")
        });
    }

    let urls = parse_url_lines(&String::from_utf8_lossy(&output.stdout), limit.max(1));
    if urls.is_empty() {
        return Err("gallery-dl returned no URLs".to_string());
    }
    Ok(urls)
}

pub fn status_label() -> String {
    match find_binary() {
        Some(path) => format!("gallery-dl: {}", path.display()),
        None => "gallery-dl: not installed (optional)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_gallery_hosts() {
        assert!(supports_url("https://www.pixiv.net/artworks/123"));
        assert!(supports_url("https://www.deviantart.com/a/b/gallery"));
        assert!(!supports_url("https://example.com/file.zip"));
        assert!(!supports_url("ftp://pixiv.net/artworks/1"));
    }

    #[test]
    fn parses_unique_url_lines() {
        let out = "https://i.example/1.png\nnoise\nhttps://i.example/1.png\nhttps://i.example/2.jpg\n";
        assert_eq!(
            parse_url_lines(out, 10),
            vec![
                "https://i.example/1.png".to_string(),
                "https://i.example/2.jpg".to_string()
            ]
        );
        assert_eq!(parse_url_lines(out, 1), vec!["https://i.example/1.png".to_string()]);
    }
}
