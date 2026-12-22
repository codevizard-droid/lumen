// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;
use urlencoding;

pub struct CratesIoProvider;

#[derive(Deserialize)]
#[allow(dead_code)]
struct CratesResponse {
    #[serde(default)]
    crates: Vec<CrateInfo>,
    #[serde(default)]
    meta: CratesMeta,
}

#[derive(Deserialize, Default)]
#[allow(dead_code)]
struct CratesMeta {
    #[serde(default)]
    total: u64,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct CrateInfo {
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    repository: Option<String>,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    documentation: Option<String>,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    categories: Vec<String>,
}

#[async_trait]
impl SearchProvider for CratesIoProvider {
    fn name(&self) -> &str {
        "crates.io"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://crates.io/api/v1/crates?q={}&per_page=20&sort=downloads",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .header("User-Agent", "Lumen/0.1.2 (https://github.com/codevizard-droid/lumen)")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        let data: CratesResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        
        for krate in data.crates.into_iter().take(15) {
            // Get the download URL for the crate
            let download_url = format!(
                "https://crates.io/api/v1/crates/{}/{}/download",
                krate.name, krate.version
            );

            let desc = format!(
                "Rust crate · v{} · {} · {} downloads",
                krate.version,
                krate.description,
                krate.downloads
            );

            results.push(SearchResult {
                id: format!("crate-{}", krate.name),
                title: krate.name,
                url: download_url,
                source: "crates.io".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: Some(desc),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Official,
                fork: false,
                rating: 4,
            });
        }

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_cratesio_search() {
        let provider = CratesIoProvider;
        let client = Client::new();
        let results = provider.search("serde", &client).await.unwrap();
        println!("crates.io results: {:?}", results);
        assert!(!results.is_empty());
    }
}