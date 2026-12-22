// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;
use urlencoding;

pub struct NpmProvider;

#[derive(Deserialize)]
struct NpmSearchResponse {
    #[serde(default)]
    objects: Vec<NpmPackage>,
}

#[derive(Deserialize, Default)]
struct NpmPackage {
    #[serde(default)]
    package: NpmPackageInfo,
}

#[derive(Deserialize, Default)]
#[allow(dead_code)]
struct NpmPackageInfo {
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    links: NpmLinks,
}

#[derive(Deserialize, Default)]
#[allow(dead_code)]
struct NpmLinks {
    #[serde(default)]
    npm: String,
    #[serde(default)]
    homepage: String,
    #[serde(default)]
    repository: String,
}

#[async_trait]
impl SearchProvider for NpmProvider {
    fn name(&self) -> &str {
        "npm"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://registry.npmjs.org/-/v1/search?text={}&size=20",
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

        let data: NpmSearchResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        
        for obj in data.objects.into_iter().take(15) {
            let pkg = obj.package;
            
            // Get the tarball URL
            let tarball_url = format!("https://registry.npmjs.org/{}/-/{}-{}.tgz", pkg.name, pkg.name, pkg.version);
            
            let desc = format!(
                "npm package · v{} · {}",
                pkg.version,
                pkg.description
            );

            results.push(SearchResult {
                id: format!("npm-{}", pkg.name),
                title: pkg.name,
                url: tarball_url,
                source: "npm".into(),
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
    async fn test_npm_search() {
        let provider = NpmProvider;
        let client = Client::new();
        let results = provider.search("express", &client).await.unwrap();
        println!("npm results: {:?}", results);
        assert!(!results.is_empty());
    }
}