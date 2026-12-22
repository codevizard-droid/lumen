// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;
use urlencoding;

pub struct SnapcraftProvider;

#[derive(Deserialize)]
struct SnapcraftResponse {
    #[serde(rename = "_embedded")]
    embedded: Option<SnapcraftEmbedded>,
}

#[derive(Deserialize)]
struct SnapcraftEmbedded {
    #[serde(rename = "clickindex:package")]
    packages: Vec<SnapcraftPackage>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct SnapcraftPackage {
    name: String,
    title: String,
    summary: String,
    description: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    channel: String,
    #[serde(default)]
    revision: String,
    #[serde(default)]
    install_date: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    download_url: String,
    #[serde(default)]
    confinement: String,
    #[serde(default)]
    base: String,
    #[serde(default)]
    architectures: Vec<String>,
    #[serde(default)]
    publisher: SnapcraftPublisher,
}

#[derive(Deserialize, Default)]
#[allow(dead_code)]
struct SnapcraftPublisher {
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    validation: String,
}

#[async_trait]
impl SearchProvider for SnapcraftProvider {
    fn name(&self) -> &str {
        "Snapcraft"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://api.snapcraft.io/v2/snaps/search?q={}&size=20",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        let data: SnapcraftResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        
        if let Some(embedded) = data.embedded {
            for pkg in embedded.packages.into_iter().take(15) {
                let title = if pkg.title.is_empty() { pkg.name.clone() } else { pkg.title.clone() };
                
                let desc = format!(
                    "Snap · {} · {} · v{} · {}",
                    pkg.channel,
                    pkg.confinement,
                    pkg.version,
                    pkg.summary
                );

                let download_url = if pkg.download_url.starts_with("http") {
                    pkg.download_url
                } else {
                    format!("https://snapcraft.io/{}", pkg.name)
                };

                results.push(SearchResult {
                    id: format!("snap-{}", pkg.name),
                    title,
                    url: download_url,
                    source: "Snapcraft".into(),
                    category: "app".into(),
                    size: if pkg.size > 0 { Some(pkg.size) } else { None },
                    seeders: None,
                    risk: "safe".into(),
                    description: Some(desc),
                    thumbnail: None,
                    score: 0.0,
                    trust: TrustLevel::Verified,
                    fork: false,
                    rating: 3,
                });
            }
        }

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_snapcraft_search() {
        let provider = SnapcraftProvider;
        let client = Client::new();
        let results = provider.search("vlc", &client).await.unwrap();
        println!("Snapcraft results: {:?}", results);
        assert!(!results.is_empty());
    }
}