use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

pub struct FlathubProvider;

#[derive(Deserialize)]
struct FlathubPackage {
    #[serde(rename = "appId")]
    id: String,
    name: String,
}

#[async_trait]
impl SearchProvider for FlathubProvider {
    fn name(&self) -> &str {
        "Flathub"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://flathub.org/api/v2/search/query?query={}",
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

        let data: Vec<FlathubPackage> = resp.json().await.map_err(|e| e.to_string())?;
        
        let mut results = Vec::new();
        for pkg in data.into_iter().take(10) {
            results.push(SearchResult {
                id: format!("flathub-{}", pkg.id),
                title: pkg.name,
                url: format!("https://flathub.org/apps/{}", pkg.id),
                source: "Flathub".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: Some("Flathub package".into()),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Official,
                fork: false,
                rating: 5,
            });
        }

        Ok(results)
    }
}
