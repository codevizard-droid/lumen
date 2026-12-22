// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use urlencoding;

pub struct PyPIProvider;

async fn package_results(client: &Client, name: &str) -> Vec<SearchResult> {
    let pkg_url = format!(
        "https://pypi.org/pypi/{}/json",
        urlencoding::encode(name.trim())
    );
    let pkg_resp = match client
        .get(&pkg_url)
        .header("Accept", "application/json")
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        _ => return Vec::new(),
    };

    let json: serde_json::Value = match pkg_resp.json().await {
        Ok(j) => j,
        Err(_) => return Vec::new(),
    };

    let latest_version = json
        .get("info")
        .and_then(|i| i.get("version"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if latest_version.is_empty() {
        return Vec::new();
    }

    let summary = json
        .get("info")
        .and_then(|i| i.get("summary"))
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string();

    let Some(files) = json
        .get("releases")
        .and_then(|r| r.get(&latest_version))
        .and_then(|f| f.as_array())
    else {
        return Vec::new();
    };

    let mut results = Vec::new();
    for file in files.iter().take(6) {
        let Some(url) = file.get("url").and_then(|u| u.as_str()) else {
            continue;
        };
        let packagetype = file.get("packagetype").and_then(|p| p.as_str()).unwrap_or("");
        let filename = file
            .get("filename")
            .and_then(|f| f.as_str())
            .unwrap_or("");
        let size = file.get("size").and_then(|s| s.as_u64()).unwrap_or(0);

        // Only return wheel files (binary distributions) or source tarballs.
        if packagetype != "bdist_wheel" && packagetype != "sdist" {
            continue;
        }

        let desc = if summary.is_empty() {
            format!(
                "{} · v{} · {} KB",
                packagetype,
                latest_version,
                size / 1024
            )
        } else {
            format!(
                "{} · {} · v{} · {} KB",
                summary,
                packagetype,
                latest_version,
                size / 1024
            )
        };

        results.push(SearchResult {
            id: format!("pypi-{}-{}", name, filename),
            title: format!("{} ({})", name, latest_version),
            url: url.to_string(),
            source: "PyPI".into(),
            category: "app".into(),
            size: Some(size),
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
    results
}

#[async_trait]
impl SearchProvider for PyPIProvider {
    fn name(&self) -> &str {
        "PyPI"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // PyPI has no public JSON search API. Try the HTML search page for
        // package names, then fetch each package's JSON metadata. PyPI can
        // answer the search page with a JS challenge; in that case fall back
        // to looking up the query as an exact package name.
        let mut names: Vec<String> = Vec::new();

        let search_url = format!(
            "https://pypi.org/search/?q={}",
            urlencoding::encode(query)
        );
        if let Ok(resp) = client
            .get(&search_url)
            .header("Accept", "text/html")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(html) = resp.text().await {
                    if let Ok(name_selector) =
                        Selector::parse("a.package-snippet .package-snippet__name")
                    {
                        let document = Html::parse_document(&html);
                        names = document
                            .select(&name_selector)
                            .filter_map(|el| el.text().next().map(|s| s.trim().to_string()))
                            .filter(|s| !s.is_empty())
                            .take(8)
                            .collect();
                    }
                }
            }
        }

        if names.is_empty() {
            let trimmed = query.trim().to_lowercase();
            if !trimmed.is_empty() {
                names.push(trimmed.clone());
                let hyphenated = trimmed.replace(' ', "-");
                if hyphenated != trimmed {
                    names.push(hyphenated);
                }
            }
        }

        let mut results = Vec::new();
        for name in names {
            results.extend(package_results(client, &name).await);
        }

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_pypi_search() {
        let provider = PyPIProvider;
        let client = Client::new();
        let results = provider.search("requests", &client).await.unwrap();
        assert!(!results.is_empty());
    }
}
