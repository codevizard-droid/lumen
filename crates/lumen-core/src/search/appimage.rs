// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;
use std::time::{Duration, Instant};

pub struct AppImageHubProvider;

#[derive(Clone, Deserialize)]
struct AppImageEntry {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    links: Vec<serde_json::Value>,
}

static CACHE: std::sync::OnceLock<tokio::sync::Mutex<Option<(Instant, Vec<AppImageEntry>)>>> =
    std::sync::OnceLock::new();

fn entry_download_url(entry: &AppImageEntry) -> Option<String> {
    // links may be objects with a `url` field or plain strings.
    let mut candidates: Vec<String> = entry
        .links
        .iter()
        .filter_map(|link| match link {
            serde_json::Value::String(url) => Some(url.clone()),
            serde_json::Value::Object(map) => map
                .get("url")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            _ => None,
        })
        .filter(|url| url.starts_with("http"))
        .collect();
    // Prefer a direct AppImage download, then any executable/package link.
    candidates.sort_by_key(|url| {
        let lower = url.to_lowercase();
        if lower.ends_with(".appimage") {
            0
        } else if lower.contains("download") || lower.contains("releases/download") {
            1
        } else {
            2
        }
    });
    candidates.into_iter().next()
}

async fn load_entries(client: &Client) -> Vec<AppImageEntry> {
    let lock = CACHE.get_or_init(|| tokio::sync::Mutex::new(None));
    {
        let guard = lock.lock().await;
        if let Some((fetched, entries)) = guard.as_ref() {
            if fetched.elapsed() < Duration::from_secs(6 * 3600) {
                return entries.clone();
            }
        }
    }
    let fetched = tokio::time::timeout(
        Duration::from_secs(7),
        client
            .get("https://appimage.github.io/apps.json")
            .header("Accept", "application/json")
            .send(),
    )
    .await
    .ok()
    .and_then(|r| r.ok())
    .filter(|r| r.status().is_success());
    let Some(response) = fetched else {
        return Vec::new();
    };
    let Ok(entries) = response.json::<Vec<AppImageEntry>>().await else {
        return Vec::new();
    };
    *lock.lock().await = Some((Instant::now(), entries.clone()));
    entries
}

#[async_trait]
impl SearchProvider for AppImageHubProvider {
    fn name(&self) -> &str {
        "AppImageHub"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        let entries = load_entries(client).await;
        let mut results = Vec::new();
        for entry in entries {
            if entry.name.is_empty() {
                continue;
            }
            let haystack = format!(
                "{} {}",
                entry.name,
                entry.description.clone().unwrap_or_default()
            )
            .to_lowercase();
            if !haystack.contains(&needle) {
                continue;
            }
            let Some(url) = entry_download_url(&entry) else {
                continue;
            };
            let description = entry
                .description
                .filter(|d| !d.trim().is_empty())
                .map(|d| format!("AppImage · {}", d.trim()))
                .unwrap_or_else(|| "AppImage".to_string());
            results.push(SearchResult {
                id: format!("appimage-{}", entry.name),
                title: entry.name.clone(),
                url,
                source: "AppImageHub".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: Some(description),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Verified,
                fork: false,
                rating: 4,
            });
            if results.len() >= 10 {
                break;
            }
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_appimage_link_is_preferred() {
        let entry = AppImageEntry {
            name: "Tool".into(),
            description: None,
            links: vec![
                serde_json::json!({"url": "https://example.test/homepage"}),
                serde_json::json!({"url": "https://example.test/download/tool-1.0.AppImage"}),
            ],
        };
        assert_eq!(
            entry_download_url(&entry).as_deref(),
            Some("https://example.test/download/tool-1.0.AppImage")
        );
    }
}
