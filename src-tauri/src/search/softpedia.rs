use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use urlencoding;

pub struct SoftpediaProvider;

#[async_trait]
impl SearchProvider for SoftpediaProvider {
    fn name(&self) -> &str {
        "Softpedia"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://search.softpedia.com/search.php?q={}",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("User-Agent", "Lumen/0.1.2")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let body = resp.text().await.map_err(|e| e.to_string())?;
        let document = Html::parse_document(&body);
        
        // Softpedia search results selector
        let item_selector = Selector::parse(".search-result-item").map_err(|e| e.to_string())?;
        let title_selector = Selector::parse("h3 a").map_err(|e| e.to_string())?;
        let link_selector = Selector::parse("h3 a").map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        for element in document.select(&item_selector).take(10) {
            if let (Some(title_el), Some(link_el)) = (element.select(&title_selector).next(), element.select(&link_selector).next()) {
                let title = title_el.text().collect::<Vec<_>>().join("");
                let href = link_el.value().attr("href").unwrap_or("").to_string();
                
                results.push(SearchResult {
                    id: format!("softpedia-{}", title),
                    title,
                    url: href,
                    source: "Softpedia".into(),
                    category: "app".into(),
                    size: None,
                    seeders: None,
                    risk: "safe".into(),
                    description: Some("Softpedia mirror".into()),
                    thumbnail: None,
                    score: 0.0,
                    trust: TrustLevel::Verified,
                    fork: false,
                    rating: 4,
                });
            }
        }
        Ok(results)
    }
}
