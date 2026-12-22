// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use urlencoding;

pub struct FossHubProvider;

#[async_trait]
impl SearchProvider for FossHubProvider {
    fn name(&self) -> &str {
        "FossHub"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // FossHub has a simple search page
        let url = format!(
            "https://www.fosshub.com/search.html?q={}",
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

        let result_sel = Selector::parse(".search-result-item").unwrap();
        let title_sel = Selector::parse(".search-result-title a").unwrap();
        let desc_sel = Selector::parse(".search-result-desc").unwrap();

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

            let software_url = if href.starts_with("http") {
                href.to_string()
            } else {
                format!("https://www.fosshub.com{}", href)
            };

            let description = element
                .select(&desc_sel)
                .next()
                .map(|s| s.text().collect::<Vec<_>>().join(" ").trim().to_string())
                .unwrap_or_default();

            results.push(SearchResult {
                id: format!("fh-{}", uuid::Uuid::new_v4()),
                title,
                url: software_url,
                source: "FossHub".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: (!description.is_empty()).then_some(description),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Official,
                fork: false,
                rating: 4,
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
    async fn test_fosshub_search() {
        let provider = FossHubProvider;
        let client = Client::new();
        let results = provider.search("vlc", &client).await.unwrap();
        println!("FossHub results: {:?}", results);
        assert!(!results.is_empty());
    }
}