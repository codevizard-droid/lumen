// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;
use urlencoding;

pub struct MicrosoftStoreProvider;

#[derive(Deserialize, Default)]
struct StoreResponse {
    #[serde(default)]
    products: Vec<StoreProduct>,
}

#[derive(Deserialize, Default)]
#[allow(dead_code)]
struct StoreProduct {
    #[serde(rename = "productId")]
    product_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    package_type: String,
    #[serde(default)]
    architectures: Vec<String>,
    #[serde(default)]
    min_windows_version: String,
    #[serde(default)]
    images: Vec<StoreImage>,
    #[serde(default)]
    developer: StoreDeveloper,
}

#[derive(Deserialize, Default)]
#[allow(dead_code)]
struct StoreImage {
    #[serde(default)]
    image_type: String,
    #[serde(default)]
    url: String,
}

#[derive(Deserialize, Default)]
#[allow(dead_code)]
struct StoreDeveloper {
    #[serde(default)]
    name: String,
    #[serde(default)]
    website: String,
}

#[async_trait]
impl SearchProvider for MicrosoftStoreProvider {
    fn name(&self) -> &str {
        "Microsoft Store"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // Use the public Microsoft Store search API
        let url = format!(
            "https://storeedgefd.dsx.mp.microsoft.com/v9.0/search?q={}&top=20&market=US&lang=en-US",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        let data: StoreResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        
        for product in data.products.into_iter().take(15) {
            // Filter for installable packages (not just web apps)
            let is_installable = product.package_type != "WebApp" 
                && product.package_type != "XboxOne"
                && product.package_type != "Holographic";

            if !is_installable {
                continue;
            }

            let title = if product.title.is_empty() { product.product_id.clone() } else { product.title.clone() };
            
            let arch = product.architectures.join(", ");
            let desc = format!(
                "MSIX/AppX · {} · v{} · {} · by {}",
                arch,
                product.version,
                product.package_type,
                product.developer.name
            );

            // Microsoft Store install links
            let store_url = format!(
                "ms-windows-store://pdp/?productid={}",
                product.product_id
            );

            results.push(SearchResult {
                id: format!("msstore-{}", product.product_id),
                title,
                url: store_url,
                source: "Microsoft Store".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: Some(desc),
                thumbnail: product.images.first().map(|i| i.url.clone()),
                score: 0.0,
                trust: TrustLevel::Official,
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
    async fn test_microsoft_store_search() {
        let provider = MicrosoftStoreProvider;
        let client = Client::new();
        let results = provider.search("vlc", &client).await.unwrap();
        println!("Microsoft Store results: {:?}", results);
        assert!(!results.is_empty());
    }
}