// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

pub struct GitLabProvider;

#[derive(Deserialize)]
struct GlProject {
    id: u64,
    name: String,
    path_with_namespace: String,
    web_url: String,
    description: Option<String>,
    #[serde(default)]
    star_count: u64,
}

#[async_trait]
impl SearchProvider for GitLabProvider {
    fn name(&self) -> &str {
        "GitLab"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://gitlab.com/api/v4/projects?search={}&per_page=10&order_by=star_count&sort=desc",
            urlencoding::encode(query)
        );
        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("GitLab API error: {}", resp.status()));
        }
        let projects: Vec<GlProject> = resp.json().await.map_err(|e| e.to_string())?;
        Ok(projects
            .into_iter()
            .take(10)
            .map(|project| {
                let desc = project
                    .description
                    .filter(|d| !d.trim().is_empty())
                    .map(|d| format!("{d} · ★ {}", project.star_count))
                    .unwrap_or_else(|| format!("{} · ★ {}", project.name, project.star_count));
                SearchResult {
                    id: format!("gitlab-{}", project.id),
                    title: project.path_with_namespace.clone(),
                    url: project.web_url,
                    source: "GitLab".into(),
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
