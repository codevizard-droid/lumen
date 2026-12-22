// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Favicon/icon fetching and on-disk caching for search results.
//!
//! Search groups describe where a file comes from (official site, mirror,
//! package repository). Showing the source's own icon makes the result list
//! recognisable at a glance; when a host has no usable favicon the UI falls
//! back to a coloured category glyph. Nothing here is required for search to
//! work — every failure simply yields `None`.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

const ICON_SIZE: u32 = 64;
const MAX_ICON_BYTES: u64 = 1_500_000;
const FETCH_TIMEOUT: Duration = Duration::from_secs(6);

/// Extract the host (without a leading `www.`) from an HTTP(S) URL.
pub fn host_from_url(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = if host_port.starts_with('[') {
        // IPv6 literal: keep as-is up to the closing bracket.
        host_port
            .split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        host_port.split(':').next().unwrap_or("").to_string()
    };
    let host = host.trim_end_matches('.').to_lowercase();
    if host.is_empty() || host.contains(' ') || host.contains('/') {
        return None;
    }
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    if host.is_empty() { None } else { Some(host) }
}

/// Stable cache file name for a host.
pub fn cache_file(cache_dir: &Path, host: &str) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    host.hash(&mut hasher);
    cache_dir.join(format!("{:016x}.png", hasher.finish()))
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
        )
        .timeout(FETCH_TIMEOUT)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

fn normalize_icon(bytes: &[u8]) -> Option<Vec<u8>> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let resized = decoded
        .resize(ICON_SIZE, ICON_SIZE, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(resized)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(png)
}

async fn fetch_bytes(url: &str) -> Option<Vec<u8>> {
    let response = client().get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    if let Some(length) = response.content_length() {
        if length > MAX_ICON_BYTES {
            return None;
        }
    }
    let bytes = response.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_ICON_BYTES {
        return None;
    }
    Some(bytes.to_vec())
}

/// Return a cached PNG icon path for `host`, downloading it on first use.
/// Tries the site's own favicon first, then a public favicon resolver.
pub async fn icon_for_host(cache_dir: &Path, host: &str) -> Option<PathBuf> {
    let host = host.trim().to_lowercase();
    if host.is_empty() {
        return None;
    }
    let path = cache_file(cache_dir, &host);
    if path.is_file() {
        return Some(path);
    }
    if tokio::fs::create_dir_all(cache_dir).await.is_err() {
        return None;
    }
    let candidates = [
        format!("https://{host}/favicon.ico"),
        format!("https://icons.duckduckgo.com/ip3/{host}.ico"),
    ];
    for url in candidates {
        let Some(bytes) = fetch_bytes(&url).await else {
            continue;
        };
        let Some(png) = normalize_icon(&bytes) else {
            continue;
        };
        // Write atomically so a concurrent reader never sees a partial file.
        let tmp = path.with_extension("tmp");
        if tokio::fs::write(&tmp, &png).await.is_ok() && tokio::fs::rename(&tmp, &path).await.is_ok()
        {
            return Some(path);
        }
        let _ = tokio::fs::remove_file(&tmp).await;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_normalized_hosts() {
        assert_eq!(
            host_from_url("https://www.example.com/path/file.zip?x=1"),
            Some("example.com".to_string())
        );
        assert_eq!(
            host_from_url("http://downloads.example.org:8080/a"),
            Some("downloads.example.org".to_string())
        );
        assert_eq!(host_from_url("magnet:?xt=urn:btih:abc"), None);
        assert_eq!(host_from_url("not a url"), None);
        assert_eq!(host_from_url("https:///nohost"), None);
    }

    #[test]
    fn cache_hit_returns_existing_file_without_network() {
        let dir = std::env::temp_dir().join(format!(
            "lumen-icon-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let host = "cache-test.invalid";
        let path = cache_file(&dir, host);
        std::fs::write(&path, b"png").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let found = rt.block_on(icon_for_host(&dir, host));
        assert_eq!(found, Some(path));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
