// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use crate::resolver::is_release_asset;
use crate::security::assess_risk_provisional;
use async_trait::async_trait;
use futures_util::future::join_all;
use reqwest::Client;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How many repositories get their latest release expanded into individual
/// download sources. Each one costs a GitHub API request and the
/// unauthenticated quota is 60 per hour, so keep this small.
const ENRICHED_REPOS: usize = 6;

/// Release assets change rarely; cache them so repeated searches do not spend
/// the GitHub quota again.
const ASSET_CACHE_TTL: Duration = Duration::from_secs(60 * 60);

pub struct GithubProvider;

#[derive(Deserialize)]
struct GhResponse {
    items: Vec<GhItem>,
}

#[derive(Deserialize)]
struct GhItem {
    full_name: String,
    html_url: String,
    description: Option<String>,
    stargazers_count: u64,
    language: Option<String>,
    owner: GhOwner,
    size: u64,
    #[serde(default)]
    fork: bool,
}

#[derive(Deserialize)]
struct GhOwner {
    avatar_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize, Clone)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

struct CachedAssets {
    fetched: Instant,
    assets: Vec<GhAsset>,
}

fn cache() -> &'static Mutex<HashMap<String, CachedAssets>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CachedAssets>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cached_assets(repo: &str) -> Option<Vec<GhAsset>> {
    let cache = cache().lock().ok()?;
    let entry = cache.get(repo)?;
    (entry.fetched.elapsed() < ASSET_CACHE_TTL).then(|| entry.assets.clone())
}

fn store_assets(repo: &str, assets: &[GhAsset]) {
    if let Ok(mut cache) = cache().lock() {
        cache.insert(
            repo.to_string(),
            CachedAssets {
                fetched: Instant::now(),
                assets: assets.to_vec(),
            },
        );
    }
}

async fn fetch(client: &Client, url: &str) -> Result<Vec<GhItem>, String> {
    let resp = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API error: {}", resp.status()));
    }

    let data: GhResponse = resp.json().await.map_err(|e| e.to_string())?;
    Ok(data.items)
}

async fn fetch_assets(client: &Client, repo: &str) -> Vec<GhAsset> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = match client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => resp,
        _ => return Vec::new(),
    };

    resp.json::<GhRelease>()
        .await
        .map(|release| release.assets)
        .unwrap_or_default()
}

/// Prefer builds for the machine Lumen is running on, then the other
/// platforms. The order is preserved by the stable sort in the grouping step.
fn asset_rank(name: &str) -> i32 {
    let name = name.to_lowercase();
    let mut rank = 0;

    if cfg!(target_os = "windows") {
        if name.contains("win") || name.ends_with(".exe") || name.ends_with(".msi") {
            rank += 20;
        }
        if name.contains("x64") || name.contains("amd64") || name.contains("x86_64") {
            rank += 5;
        }
        if name.contains("arm64") {
            rank += 2;
        }
        if name.contains("mac") || name.contains("darwin") || name.contains("linux") {
            rank -= 10;
        }
    } else if cfg!(target_os = "linux") {
        if name.contains("linux")
            || name.ends_with(".appimage")
            || name.ends_with(".deb")
            || name.ends_with(".rpm")
        {
            rank += 20;
        }
        if name.contains("x64") || name.contains("amd64") || name.contains("x86_64") {
            rank += 5;
        }
        if name.contains("win") || name.contains("mac") || name.contains("darwin") {
            rank -= 10;
        }
    } else if cfg!(target_os = "macos") {
        if name.contains("mac")
            || name.contains("darwin")
            || name.ends_with(".dmg")
            || name.ends_with(".pkg")
        {
            rank += 20;
        }
        if name.contains("arm64") || name.contains("aarch64") {
            rank += 5;
        }
        if name.contains("win") || name.contains("linux") {
            rank -= 10;
        }
    }

    rank
}

fn normalized(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Keep the assets that look like the program itself. Release pages often
/// carry components (`mksnapshot`, `ffmpeg`, `xcache`) next to the product;
/// those share no prefix with the repository name, so they are dropped.
fn product_assets(repo: &str, assets: Vec<GhAsset>) -> Vec<GhAsset> {
    let key = normalized(repo.rsplit('/').next().unwrap_or(repo));
    let filtered: Vec<GhAsset> = assets
        .into_iter()
        .filter(|asset| is_release_asset(&asset.name))
        .collect();

    if key.is_empty() {
        return filtered;
    }

    let matching: Vec<GhAsset> = filtered
        .iter()
        .filter(|asset| normalized(&asset.name).contains(&key))
        .cloned()
        .collect();

    if matching.is_empty() {
        filtered
    } else {
        matching
    }
}

fn repo_result(item: GhItem) -> SearchResult {
    let risk = assess_risk_provisional(&item.full_name, &item.html_url, "GitHub");
    let lang = item
        .language
        .map(|l| format!(" · {}", l))
        .unwrap_or_default();
    let description_text = item.description.clone().unwrap_or_default();
    let desc = format!(
        "{}{} · ★ {}",
        description_text,
        lang,
        item.stargazers_count
    );

    let category = if super::category::looks_like_game(&item.full_name)
        || super::category::looks_like_game(&description_text)
        || super::category::url_looks_like_game(&item.html_url)
    {
        "game"
    } else {
        "app"
    };
    SearchResult {
        id: format!("gh-{}", item.full_name),
        title: item.full_name.clone(),
        url: item.html_url,
        source: "GitHub".into(),
        category: category.into(),
        size: Some(item.size * 1024),
        seeders: None,
        risk,
        description: Some(desc),
        thumbnail: Some(item.owner.avatar_url),
        score: 0.0,
        trust: TrustLevel::Official,
        fork: item.fork,
        rating: 5,
    }
}

fn asset_result(item: &GhItem, asset: GhAsset) -> SearchResult {
    let risk = assess_risk_provisional(&asset.name, &asset.browser_download_url, "GitHub");
    let category = if super::category::url_looks_like_game(&asset.browser_download_url)
        || super::category::looks_like_game(&asset.name)
        || super::category::looks_like_game(&item.full_name)
    {
        "game"
    } else {
        super::category::category_for_url(&asset.browser_download_url)
    };
    SearchResult {
        id: format!("gh-{}-{}", item.full_name, asset.name),
        title: item.full_name.clone(),
        url: asset.browser_download_url,
        source: "GitHub".into(),
        category: category.into(),
        size: Some(asset.size),
        seeders: None,
        risk,
        description: Some(asset.name),
        thumbnail: Some(item.owner.avatar_url.clone()),
        score: 0.0,
        trust: TrustLevel::Official,
        fork: item.fork,
        rating: 5,
    }
}

#[async_trait]
impl SearchProvider for GithubProvider {
    fn name(&self) -> &str {
        "GitHub"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let encoded = urlencoding::encode(query);
        // Two complementary queries: the broad one finds projects that describe
        // themselves with the term, the `in:name` one finds the product's own
        // repositories and its add-ons (`electron-forge`, `electron-builder`).
        let broad = format!(
            "https://api.github.com/search/repositories?q={encoded}&sort=stars&order=desc&per_page=30"
        );
        let named = format!(
            "https://api.github.com/search/repositories?q={encoded}+in%3Aname&sort=stars&order=desc&per_page=30"
        );

        let (broad, named) = match (fetch(client, &broad).await, fetch(client, &named).await) {
            (Ok(broad), Ok(named)) => (broad, named),
            (Ok(broad), Err(_)) => (broad, Vec::new()),
            (Err(_), Ok(named)) => (Vec::new(), named),
            (Err(broad), Err(named)) => {
                return Err(format!("{broad}; {named}"));
            }
        };

        let mut seen = HashSet::new();
        let items: Vec<GhItem> = broad
            .into_iter()
            .chain(named)
            .filter(|item| seen.insert(item.full_name.clone()))
            .collect();

        // Expand the most relevant repositories into their individual release
        // assets: one source per installer/archive instead of one link to the
        // release page.
        let enrich: Vec<String> = items
            .iter()
            .take(ENRICHED_REPOS)
            .map(|item| item.full_name.clone())
            .collect();

        let mut assets: HashMap<String, Vec<GhAsset>> = HashMap::new();
        let mut missing = Vec::new();
        for repo in &enrich {
            match cached_assets(repo) {
                Some(cached) => {
                    assets.insert(repo.clone(), cached);
                }
                None => missing.push(repo.clone()),
            }
        }

        if !missing.is_empty() {
            let fetched = join_all(missing.iter().map(|repo| fetch_assets(client, repo))).await;
            for (repo, list) in missing.into_iter().zip(fetched) {
                store_assets(&repo, &list);
                assets.insert(repo, list);
            }
        }

        let mut results = Vec::new();
        for item in items {
            let mut usable = product_assets(
                &item.full_name,
                assets.remove(&item.full_name).unwrap_or_default(),
            );

            if usable.is_empty() {
                // No release assets (or none that are the program itself):
                // keep the release page, which the resolver turns into the
                // best installer.
                results.push(repo_result(item));
                continue;
            }

            usable.sort_by(|a, b| {
                asset_rank(&b.name)
                    .cmp(&asset_rank(&a.name))
                    .then_with(|| b.size.cmp(&a.size))
            });
            results.extend(usable.into_iter().map(|asset| asset_result(&item, asset)));
        }

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> GhAsset {
        GhAsset {
            name: name.into(),
            browser_download_url: format!("https://example.com/{name}"),
            size: 1,
        }
    }

    #[test]
    fn components_are_not_download_sources() {
        let names: Vec<String> = product_assets(
            "electron/electron",
            vec![
                asset("electron-v45-win32-x64.zip"),
                asset("electron-v45-win32-x64-pdb.zip"),
                asset("mksnapshot-v45-win32-x64.zip"),
                asset("ffmpeg-v45-win32-x64.zip"),
                asset("xcache-v45-win32-x64.zip"),
                asset("electron-v45-linux-x64.zip"),
            ],
        )
        .into_iter()
        .map(|asset| asset.name)
        .collect();

        assert_eq!(
            names,
            vec!["electron-v45-win32-x64.zip", "electron-v45-linux-x64.zip"]
        );
    }

    #[test]
    fn unrelated_asset_names_are_kept_as_a_fallback() {
        let names: Vec<String> = product_assets(
            "telegramdesktop/tdesktop",
            vec![asset("t setup 5.0.exe"), asset("tportable.zip")],
        )
        .into_iter()
        .map(|asset| asset.name)
        .collect();

        assert_eq!(
            names.len(),
            2,
            "a repo with unrelated asset names keeps them"
        );
    }
}
