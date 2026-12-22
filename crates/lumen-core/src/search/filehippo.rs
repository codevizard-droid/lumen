// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use urlencoding;

pub struct FileHippoProvider;

#[async_trait]
impl SearchProvider for FileHippoProvider {
    fn name(&self) -> &str {
        "FileHippo"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://filehippo.com/search?q={}",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        let html = resp.text().await.map_err(|e| e.to_string())?;
        let document = Html::parse_document(&html);

        let result_sel = Selector::parse(".program-entry").unwrap();
        let title_sel = Selector::parse(".program-entry-title a").unwrap();
        let desc_sel = Selector::parse(".program-entry-desc").unwrap();
        let version_sel = Selector::parse(".program-entry-version").unwrap();

        let mut results = Vec::new();

        for element in document.select(&result_sel) {
            let link = match element.select(&title_sel).next() {
                Some(l) => l,
                None => continue,
            };
            
            let title = link.text().collect::<String>().trim().to_string();
            let href = link.value().attr("href").unwrap_or("");
            
            if title.is_empty() || href.is_empty() {
                continue;
            }

            let program_url = if href.starts_with("http") {
                href.to_string()
            } else {
                format!("https://filehippo.com{}", href)
            };

            let version = element
                .select(&version_sel)
                .next()
                .map(|s| s.text().collect::<String>().trim().to_string())
                .unwrap_or_default();

            let description = element
                .select(&desc_sel)
                .next()
                .map(|s| s.text().collect::<Vec<_>>().join(" ").trim().to_string())
                .unwrap_or_default();

            let desc = if !version.is_empty() {
                format!("v{} · {}", version, description)
            } else {
                description
            };

            results.push(SearchResult {
                id: format!("fh2-{}", uuid::Uuid::new_v4()),
                title,
                url: program_url,
                source: "FileHippo".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: (!desc.is_empty()).then_some(desc),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Verified,
                fork: false,
                rating: 3,
            });
        }

        results.truncate(10);
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_filehippo_search() {
        let provider = FileHippoProvider;
        let client = Client::new();
        let results = provider.search("vlc", &client).await.unwrap();
        println!("FileHippo results: {:?}", results);
        assert!(!results.is_empty());
    }
}