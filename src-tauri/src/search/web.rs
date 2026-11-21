use super::SearchProvider;
use crate::models::SearchResult;
use crate::security::assess_risk;
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};

pub struct WebProvider;

fn extract_real_url(href: &str) -> String {
    if let Some(pos) = href.find("uddg=") {
        let encoded = &href[pos + 5..];
        let end = encoded.find('&').unwrap_or(encoded.len());
        if let Ok(decoded) = urlencoding::decode(&encoded[..end]) {
            return decoded.to_string();
        }
    }
    if href.starts_with("//") {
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
            let title = link.text().collect::<Vec<_>>().join(" ").trim().to_string();
            let href = link.value().attr("href").unwrap_or("");
            if title.is_empty() || href.is_empty() {
                continue;
            }
            let url = extract_real_url(href);
            let description = element
                .select(&snippet_sel)
                .next()
                .map(|s| s.text().collect::<Vec<_>>().join(" ").trim().to_string())
                .unwrap_or_default();

            let risk = assess_risk(&title, &url, "Web");

            results.push(SearchResult {
                id: format!("web-{}", uuid::Uuid::new_v4()),
                title,
                url,
                source: "Web".into(),
                category: "web".into(),
                size: None,
                seeders: None,
                risk,
                description: Some(description),
                thumbnail: None,
                score: 0.0,
            });
        }

        results.truncate(15);
        Ok(results)
    }
}
