// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use crate::resolver::is_direct_file;
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};

pub struct WebProvider;

fn category_for_url(url: &str) -> &'static str {
    let path = url.to_lowercase();
    if [".mp4", ".mkv", ".webm", ".avi", ".mov"]
        .iter()
        .any(|e| path.ends_with(e))
    {
        "video"
    } else if [".mp3", ".flac", ".wav", ".ogg", ".m4a"]
        .iter()
        .any(|e| path.ends_with(e))
    {
        "audio"
    } else if [".pdf", ".epub", ".txt", ".doc", ".docx"]
        .iter()
        .any(|e| path.ends_with(e))
    {
        "document"
    } else if [
        ".exe",
        ".msi",
        ".appimage",
        ".deb",
        ".rpm",
        ".dmg",
        ".pkg",
        ".apk",
        ".jar",
        ".bin",
        ".iso",
        ".zip",
        ".7z",
        ".rar",
        ".tgz",
    ]
    .iter()
    .any(|e| path.ends_with(e))
    {
        "app"
    } else {
        "other"
    }
}

fn extract_real_url(href: &str) -> String {
    if let Some(rest) = href.strip_prefix("//duckduckgo.com/l/?uddg=") {
        if let Some(encoded) = rest.split('&').next() {
            if let Ok(decoded) = urlencoding::decode(encoded) {
                return decoded.into_owned();
            }
        }
    }
    if href.starts_with("http://") || href.starts_with("https://") {
        href.to_string()
    } else if href.starts_with("//") {
        format!("https:{}", href)
    } else if href.starts_with('/') {
        format!("https://duckduckgo.com{}", href)
    } else {
        href.to_string()
    }
}

#[async_trait]
impl SearchProvider for WebProvider {
    fn name(&self) -> &str {
        "Web"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://html.duckduckgo.com/html/?q={}",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("Web search error: {}", resp.status()));
        }

        let html = resp.text().await.map_err(|e| e.to_string())?;
        let document = Html::parse_document(&html);

        let result_sel = Selector::parse(".result").unwrap();
        let link_sel = Selector::parse("a.result__a").unwrap();
        let snippet_sel = Selector::parse(".result__snippet").unwrap();

        let mut results = Vec::new();

        for element in document.select(&result_sel) {
            let link = match element.select(&link_sel).next() {
                Some(l) => l,
                None => continue,
            };
            let href = link.value().attr("href").unwrap_or("");
            if href.is_empty() {
                continue;
            }
            let url = extract_real_url(href);
            if !is_direct_file(&url) {
                continue;
            }
            // The tile for "google" is Google, not "vscode-setup": the query
            // names the product and the file name names the source.
            let title = query.to_string();
            let category = category_for_url(&url).to_string();
            let description = element
                .select(&snippet_sel)
                .next()
                .map(|s| s.text().collect::<Vec<_>>().join(" ").trim().to_string())
                .unwrap_or_default();

            results.push(SearchResult {
                id: format!("web-{}", uuid::Uuid::new_v4()),
                title,
                url,
                source: "Web".into(),
                category,
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: (!description.is_empty()).then_some(description),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Community,
                fork: false,
                rating: 2,
            });
        }

        results.truncate(30);
        Ok(results)
    }
}
