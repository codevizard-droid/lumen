// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

pub struct AurProvider;

#[derive(Deserialize)]
struct AurResponse {
    #[serde(default)]
    results: Vec<AurPackage>,
}

#[derive(Deserialize)]
struct AurPackage {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Version", default)]
    version: String,
    #[serde(rename = "Description", default)]
    description: Option<String>,
    #[serde(rename = "NumVotes", default)]
    votes: u32,
    #[serde(rename = "PackageBase", default)]
    package_base: String,
}

#[async_trait]
impl SearchProvider for AurProvider {
    fn name(&self) -> &str {
        "AUR"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://aur.archlinux.org/rpc/v5/search/{}?by=name-desc",
            urlencoding::encode(query)
        );
        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("AUR API error: {}", resp.status()));
        }
        let data: AurResponse = resp.json().await.map_err(|e| e.to_string())?;
        Ok(data
            .results
            .into_iter()
            .filter(|pkg| !pkg.name.is_empty())
            .take(10)
            .map(|pkg| {
                let base = if pkg.package_base.is_empty() {
                    pkg.name.clone()
                } else {
                    pkg.package_base.clone()
                };
                // AUR exposes a deterministic source snapshot tarball per package.
                let url = format!("https://aur.archlinux.org/cgit/aur.git/snapshot/{base}.tar.gz");
                let description = match pkg.description.filter(|d| !d.trim().is_empty()) {
                    Some(desc) => format!("v{} · {} votes · {}", pkg.version, pkg.votes, desc.trim()),
                    None => format!("v{} · {} votes", pkg.version, pkg.votes),
                };
                SearchResult {
                    id: format!("aur-{}", pkg.name),
                    title: pkg.name.clone(),
                    url,
                    source: "AUR".into(),
                    category: "app".into(),
                    size: None,
                    seeders: None,
                    risk: "caution".into(),
                    description: Some(description),
                    thumbnail: None,
                    score: 0.0,
                    trust: TrustLevel::Community,
                    fork: false,
                    rating: 2,
                }
            })
            .collect())
    }
}
