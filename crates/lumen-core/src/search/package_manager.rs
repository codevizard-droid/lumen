// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

pub struct PackageManagerProvider;

#[derive(Deserialize)]
#[allow(dead_code)]
struct ChocolateyPackage {
    id: String,
    title: String,
    version: String,
    description: String,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    package_source_url: String,
}

impl PackageManagerProvider {
    async fn search_scoop(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // Scoop manifests live in GitHub buckets. Find a bucket whose name
        // matches the query; the resolver turns the bucket page into release
        // downloads where possible.
        let url = format!(
            "https://api.github.com/search/repositories?q={}+in%3Aname+topic%3Ascoop-bucket&sort=stars&order=desc&per_page=10",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        #[derive(Deserialize)]
        struct GhSearchResponse {
            items: Vec<GhRepo>,
        }
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct GhRepo {
            full_name: String,
            html_url: String,
            description: Option<String>,
            stargazers_count: u64,
        }

        let data: GhSearchResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        for repo in data.items.into_iter().take(5) {
            results.push(SearchResult {
                id: format!("scoop-{}", repo.full_name),
                title: query.to_string(),
                url: repo.html_url,
                source: "Scoop".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: Some(format!(
                    "Scoop bucket: {} · ★ {}",
                    repo.full_name, repo.stargazers_count
                )),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Verified,
                fork: false,
                rating: 3,
            });
        }

        Ok(results)
    }

    async fn search_chocolatey(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://community.chocolatey.org/api/v2/Search()?$filter=substringof('{}',Id)&$top=10&$orderby=DownloadCount%20desc",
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

        #[derive(Deserialize)]
        struct ChocolateyResponse {
            #[serde(rename = "d")]
            packages: Vec<ChocolateyPackage>,
        }

        let data: ChocolateyResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        for pkg in data.packages.into_iter().take(10) {
            let download_url = if pkg.package_source_url.starts_with("http") {
                pkg.package_source_url
            } else {
                format!(
                    "https://community.chocolatey.org/packages/{}/{}",
                    pkg.id, pkg.version
                )
            };

            results.push(SearchResult {
                id: format!("choco-{}", pkg.id),
                title: pkg.title.clone(),
                url: download_url,
                source: "Chocolatey".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: Some(format!("v{} · {}", pkg.version, pkg.description)),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Verified,
                fork: false,
                rating: 3,
            });
        }

        Ok(results)
    }
}

#[async_trait]
impl SearchProvider for PackageManagerProvider {
    fn name(&self) -> &str {
        "Package Managers"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let mut all_results = Vec::new();

        let (scoop_res, choco_res) = tokio::join!(
            self.search_scoop(query, client),
            self.search_chocolatey(query, client)
        );

        if let Ok(res) = scoop_res {
            all_results.extend(res);
        }
        if let Ok(res) = choco_res {
            all_results.extend(res);
        }

        all_results.truncate(20);
        Ok(all_results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_chocolatey_search() {
        let provider = PackageManagerProvider;
        let client = Client::new();
        let results = provider.search_chocolatey("7zip", &client).await.unwrap();
        assert!(!results.is_empty());
    }
}
