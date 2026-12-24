// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

pub struct CodebergProvider;

#[derive(Deserialize)]
struct ForgejoSearch {
    #[serde(default)]
    data: Vec<ForgejoRepo>,
}

#[derive(Deserialize)]
struct ForgejoRepo {
    full_name: String,
    html_url: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    stars_count: u64,
}

#[async_trait]
impl SearchProvider for CodebergProvider {
    fn name(&self) -> &str {
        "Codeberg"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://codeberg.org/api/v1/repos/search?q={}&limit=10&sort=stars&order=desc",
            urlencoding::encode(query)
        );
        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("Codeberg API error: {}", resp.status()));
        }
        let data: ForgejoSearch = resp.json().await.map_err(|e| e.to_string())?;
        Ok(data
            .data
            .into_iter()
            .take(10)
            .map(|repo| {
                let desc = repo
                    .description
                    .filter(|d| !d.trim().is_empty())
                    .map(|d| format!("{d} · ★ {}", repo.stars_count))
                    .unwrap_or_else(|| format!("Codeberg · ★ {}", repo.stars_count));
                SearchResult {
                    id: format!("codeberg-{}", repo.full_name),
                    title: repo.full_name.clone(),
                    url: repo.html_url,
                    source: "Codeberg".into(),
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
                }
            })
            .collect())
    }
}
