// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;
use std::time::{Duration, Instant};

pub struct HomebrewCaskProvider;

#[derive(Clone, Deserialize)]
struct Cask {
    token: String,
    #[serde(default)]
    name: serde_json::Value,
    #[serde(default)]
    version: String,
    #[serde(default)]
    desc: Option<String>,
    #[serde(default)]
    url: serde_json::Value,
}

static CACHE: std::sync::OnceLock<tokio::sync::Mutex<Option<(Instant, Vec<Cask>)>>> =
    std::sync::OnceLock::new();

fn cask_name(cask: &Cask) -> String {
    let first = match &cask.name {
        serde_json::Value::String(name) => Some(name.clone()),
        serde_json::Value::Array(names) => names
            .iter()
            .filter_map(|n| n.as_str())
            .find(|n| !n.trim().is_empty())
            .map(str::to_string),
        _ => None,
    };
    first
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| cask.token.clone())
}

fn cask_url(cask: &Cask) -> Option<String> {
    match &cask.url {
        serde_json::Value::String(url) if url.starts_with("http") => Some(url.clone()),
        serde_json::Value::Object(map) => map
            .get("url")
            .and_then(|v| v.as_str())
            .filter(|url| url.starts_with("http"))
            .map(str::to_string),
        _ => None,
    }
}

async fn load_casks(client: &Client) -> Vec<Cask> {
    let lock = CACHE.get_or_init(|| tokio::sync::Mutex::new(None));
    {
        let guard = lock.lock().await;
        if let Some((fetched, casks)) = guard.as_ref() {
            if fetched.elapsed() < Duration::from_secs(6 * 3600) {
                return casks.clone();
            }
        }
    }
    let fetched = tokio::time::timeout(
        Duration::from_secs(7),
        client
            .get("https://formulae.brew.sh/api/cask.json")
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
    let Ok(casks) = response.json::<Vec<Cask>>().await else {
        return Vec::new();
    };
    *lock.lock().await = Some((Instant::now(), casks.clone()));
    casks
}

#[async_trait]
impl SearchProvider for HomebrewCaskProvider {
    fn name(&self) -> &str {
        "Homebrew Cask"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        let casks = load_casks(client).await;
        let mut results = Vec::new();
        for cask in casks {
            let name = cask_name(&cask);
            let haystack = format!("{} {} {}", cask.token, name, cask.desc.clone().unwrap_or_default())
                .to_lowercase();
            if !haystack.contains(&needle) {
                continue;
            }
            let Some(url) = cask_url(&cask) else {
                continue;
            };
            let description = match cask.desc.filter(|d| !d.trim().is_empty()) {
                Some(desc) => format!("cask · {} · v{} · {}", cask.token, cask.version, desc.trim()),
                None => format!("cask · {} · v{}", cask.token, cask.version),
            };
            results.push(SearchResult {
                id: format!("brew-{}", cask.token),
                title: name,
                url,
                source: "Homebrew Cask".into(),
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
