// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Provider driven by declarative site recipes (`crate::recipes`).
//!
//! Recipes are data: a search URL template plus optional CSS selector and
//! include/exclude regexes. Each matching link becomes a source result under
//! the searched product title, so new sites can be covered by updating the
//! signed recipes catalog instead of rebuilding the application.

use super::SearchProvider;
use super::category::category_for_url;
use crate::models::{SearchResult, TrustLevel};
use crate::recipes::{self, Recipe, RecipeCatalog};
use async_trait::async_trait;
use regex::Regex;
use reqwest::Client;
use scraper::{Html, Selector};
use std::time::Duration;

pub struct RecipesProvider;

fn resolve_link(base: &reqwest::Url, href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty()
        || href.starts_with('#')
        || href.starts_with("javascript:")
        || href.starts_with("mailto:")
        || href.starts_with("data:")
    {
        return None;
    }
    let parsed = match reqwest::Url::parse(href) {
        Ok(url) => url,
        Err(_) => base.join(href).ok()?,
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    Some(parsed.to_string())
}

/// Extract the file links offered by a search result page according to a
/// recipe. Pure and synchronous so it can be unit-tested without the network.
pub fn extract_recipe_links(
    recipe: &Recipe,
    page_url: &str,
    html: &str,
) -> Vec<(String, String)> {
    let Ok(base) = reqwest::Url::parse(page_url) else {
        return Vec::new();
    };
    let selector_text = recipe
        .link_selector
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("a[href]");
    let Ok(selector) = Selector::parse(selector_text) else {
        return Vec::new();
    };
    let include: Vec<Regex> = recipe
        .include
        .iter()
        .filter_map(|pattern| Regex::new(pattern).ok())
        .collect();
    let exclude: Vec<Regex> = recipe
        .exclude
        .iter()
        .filter_map(|pattern| Regex::new(pattern).ok())
        .collect();

    let document = Html::parse_document(html);
    let mut seen = std::collections::HashSet::new();
    let mut links = Vec::new();
    for element in document.select(&selector) {
        let Some(href) = element.value().attr("href").or_else(|| element.value().attr("src")) else {
            continue;
        };
        let Some(url) = resolve_link(&base, href) else {
            continue;
        };
        if exclude.iter().any(|re| re.is_match(&url)) {
            continue;
        }
        if !include.is_empty() {
            if !include.iter().any(|re| re.is_match(&url)) {
                continue;
            }
        } else if !crate::page::looks_like_file(&url) {
            continue;
        }
        if !seen.insert(url.clone()) {
            continue;
        }
        let anchor = element.text().collect::<Vec<_>>().join(" ").trim().to_string();
        let filename = url
            .split('/')
            .next_back()
            .map(|part| part.split('?').next().unwrap_or(part))
            .and_then(|part| urlencoding::decode(part).ok())
            .map(|part| part.into_owned())
            .filter(|part| !part.is_empty())
            .unwrap_or_else(|| "download".to_string());
        let title = if anchor.is_empty() || anchor.len() > 120 {
            filename
        } else {
            format!("{filename} — {anchor}")
        };
        links.push((url, title));
        if links.len() >= 20 {
            break;
        }
    }
    links
}

fn trust_for(recipe: &Recipe) -> TrustLevel {
    match recipe.trust.as_deref().unwrap_or("community") {
        "official" => TrustLevel::Official,
        "verified" => TrustLevel::Verified,
        _ => TrustLevel::Community,
    }
}

fn rating_for(trust: TrustLevel) -> u8 {
    match trust {
        TrustLevel::Official => 5,
        TrustLevel::Verified => 4,
        TrustLevel::Community => 2,
    }
}

fn build_search_url(recipe: &Recipe, query: &str) -> String {
    let lower = query.to_lowercase();
    recipe
        .search_url
        .replace("{query_lower}", &urlencoding::encode(&lower))
        .replace("{query}", &urlencoding::encode(query))
}

async fn run_recipe(
    recipe: Recipe,
    query: &str,
    client: &Client,
) -> Vec<SearchResult> {
    let search_url = build_search_url(&recipe, query);
    let response = match tokio::time::timeout(
        Duration::from_secs(6),
        client
            .get(&search_url)
            .header("Accept", "text/html,application/xhtml+xml")
            .send(),
    )
    .await
    {
        Ok(Ok(response)) if response.status().is_success() => response,
        _ => return Vec::new(),
    };
    let Ok(html) = response.text().await else {
        return Vec::new();
    };
    let trust = trust_for(&recipe);
    let default_category = recipe.category.clone().unwrap_or_else(|| "app".to_string());
    extract_recipe_links(&recipe, &search_url, &html)
        .into_iter()
        .map(|(url, title)| {
            let category = if default_category == "auto" {
                category_for_url(&url).to_string()
            } else {
                default_category.clone()
            };
            SearchResult {
                id: format!("recipe-{}-{}", recipe.id, uuid::Uuid::new_v4()),
                title: query.to_string(),
                url,
                source: recipe.name.clone(),
                category,
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: Some(title),
                thumbnail: None,
                score: 0.0,
                trust,
                fork: false,
                rating: rating_for(trust),
            }
        })
        .collect()
}

#[async_trait]
impl SearchProvider for RecipesProvider {
    fn name(&self) -> &str {
        "Recipes"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let catalog: RecipeCatalog = recipes::load_catalog(Some(&recipes::default_data_dir()));
        if catalog.recipes.is_empty() || query.trim().is_empty() {
            return Ok(Vec::new());
        }
        // Bound the number of sites per query so one search stays fast.
        let recipes: Vec<Recipe> = catalog.recipes.into_iter().take(8).collect();
        let jobs = recipes.into_iter().map(|recipe| {
            let query = query.to_string();
            let client = client.clone();
            async move { run_recipe(recipe, &query, &client).await }
        });
        let mut results = Vec::new();
        for mut batch in futures_util::future::join_all(jobs).await {
            results.append(&mut batch);
        }
        results.truncate(40);
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe() -> Recipe {
        Recipe {
            id: "test".into(),
            name: "Test".into(),
            search_url: "https://example.test/files/{query_lower}/".into(),
            link_selector: None,
            include: vec![r"\.(zip|tar\.gz)$".into()],
            exclude: vec!["source".into()],
            trust: Some("official".into()),
            category: Some("app".into()),
            homepage: None,
        }
    }

    #[test]
    fn extracts_only_matching_file_links() {
        let html = r##"
            <a href="tool-1.2.tar.gz">tool 1.2</a>
            <a href="tool-1.2.zip">tool zip</a>
            <a href="source-code.zip">source</a>
            <a href="README.txt">readme</a>
            <a href="/other/abs.zip">absolute</a>
        "##;
        let links = extract_recipe_links(
            &recipe(),
            "https://example.test/files/tool/",
            html,
        );
        let urls: Vec<&str> = links.iter().map(|(url, _)| url.as_str()).collect();
        assert_eq!(
            urls,
            vec![
                "https://example.test/files/tool/tool-1.2.tar.gz",
                "https://example.test/files/tool/tool-1.2.zip",
                "https://example.test/other/abs.zip"
            ]
        );
    }

    #[test]
    fn search_url_replaces_both_placeholders() {
        let r = recipe();
        assert_eq!(
            build_search_url(&r, "My Tool"),
            "https://example.test/files/my%20tool/"
        );
        let mut raw = r;
        raw.search_url = "https://example.test/?q={query}".into();
        assert_eq!(
            build_search_url(&raw, "My Tool"),
            "https://example.test/?q=My%20Tool"
        );
    }
}
