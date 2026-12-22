// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};

pub struct FlathubProvider;

#[derive(Serialize)]
struct SearchRequest<'a> {
    query: &'a str,
}

#[derive(Deserialize)]
struct SearchResponse {
    #[serde(default)]
    hits: Vec<FlathubHit>,
}

#[derive(Deserialize)]
struct FlathubHit {
    #[serde(default)]
    app_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    developer_name: String,
    #[serde(default)]
    verification_verified: bool,
    #[serde(default)]
    icon: Option<String>,
}

#[async_trait]
impl SearchProvider for FlathubProvider {
    fn name(&self) -> &str {
        "Flathub"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // Flathub's search API is a POST endpoint. Each app is offered as its
        // `.flatpakref` file, which is the actual file a user downloads to add
        // the application to Flatpak.
        let resp = client
            .post("https://flathub.org/api/v2/search")
            .header("Accept", "application/json")
            .json(&SearchRequest { query })
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        let data: SearchResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        for hit in data.hits.into_iter().take(10) {
            if hit.app_id.trim().is_empty() {
                continue;
            }

            let title = if hit.name.trim().is_empty() {
                hit.app_id.clone()
            } else {
                hit.name.clone()
            };

            let mut description = hit.summary.trim().to_string();
            if !hit.developer_name.trim().is_empty() {
                if !description.is_empty() {
                    description.push_str(" · ");
                }
                description.push_str(hit.developer_name.trim());
            }
            description.push_str(" · Flatpak");

            results.push(SearchResult {
                id: format!("flathub-{}", hit.app_id),
                title,
                url: format!(
                    "https://dl.flathub.org/repo/appstream/{}.flatpakref",
                    hit.app_id
                ),
                source: "Flathub".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: (!description.is_empty()).then_some(description),
                thumbnail: hit.icon,
                score: 0.0,
                trust: if hit.verification_verified {
                    TrustLevel::Official
                } else {
                    TrustLevel::Verified
                },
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
    async fn test_flathub_search() {
        let provider = FlathubProvider;
        let client = Client::new();
        let results = provider.search("vlc", &client).await.unwrap();
        assert!(!results.is_empty());
        assert!(results
            .iter()
            .any(|r| r.url.ends_with(".flatpakref")));
    }
}
