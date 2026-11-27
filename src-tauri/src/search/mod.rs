use crate::models::{FileGroup, SearchResult};
use crate::ranking::score_result;
use async_trait::async_trait;
use reqwest::Client;

pub mod archive;
pub mod github;
mod group;
pub mod official;
pub mod torrent;
pub mod web;

use group::group_results;

#[async_trait]
pub trait SearchProvider: Send + Sync {
    fn name(&self) -> &str;
    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String>;
}

pub struct SearchEngine {
    providers: Vec<Box<dyn SearchProvider>>,
}

impl SearchEngine {
    pub fn new() -> Self {
        Self {
            providers: vec![
                // The vendor endpoint comes first so its display name ("Google
                // Chrome") becomes the product tile's title when it matches.
                Box::new(official::OfficialProvider),
                Box::new(github::GithubProvider),
                Box::new(archive::ArchiveProvider),
                Box::new(torrent::TorrentProvider),
                // Web is kept as a source of direct file links only. Page
                // results are discarded, so the user never leaves Lumen for a
                // browser.
                Box::new(web::WebProvider),
            ],
        }
    }

    pub async fn search(&self, query: &str, _category: Option<&str>) -> Vec<FileGroup> {
        let client = Client::builder()
            .user_agent(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
            )
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| Client::new());

        let mut tasks = Vec::new();
        for provider in &self.providers {
            let q = query.to_string();
            let c = client.clone();
            tasks.push(async move {
                match provider.search(&q, &c).await {
                    Ok(results) => results,
                    Err(e) => {
                        eprintln!("Provider {} failed: {}", provider.name(), e);
                        vec![]
                    }
                }
            });
        }

        let lists = futures_util::future::join_all(tasks).await;
        let mut all: Vec<SearchResult> = lists.into_iter().flatten().collect();

        for r in &mut all {
            score_result(r, query);
        }

        group_results(all, query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::GroupKind;

    /// Manual smoke test against the live providers:
    ///   cargo test --lib live_search -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "hits live provider APIs"]
    async fn live_search_shows_the_product_first() {
        let groups = SearchEngine::new().search("google", None).await;
        for group in &groups {
            println!(
                "{:?}\t{}\t{} sources",
                group.kind,
                group.title,
                group.sources.len()
            );
        }

        let product = groups
            .iter()
            .find(|group| group.kind == GroupKind::Product)
            .expect("a product tile");
        if cfg!(target_os = "windows") {
            assert_eq!(product.title, "Google Chrome");
            assert!(
                product
                    .sources
                    .iter()
                    .any(|source| source.source == "Official")
            );
            assert!(
                product.sources.len() >= 2,
                "the product should offer more than one download"
            );
        }
    }

    /// Same as above for any query:
    ///   $env:LUMEN_QUERY='electron'; cargo test --lib live_query -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "hits live provider APIs"]
    async fn live_query_prints_the_grouped_tiles() {
        let Ok(query) = std::env::var("LUMEN_QUERY") else {
            return;
        };

        for group in SearchEngine::new().search(&query, None).await {
            println!(
                "{:?}\t{}\tparent={:?}\t{} sources",
                group.kind,
                group.title,
                group.parent,
                group.sources.len()
            );
            for source in &group.sources {
                println!(
                    "\t{:?}\t{}\t{}\t{}",
                    source.trust,
                    source.source,
                    source.description.as_deref().unwrap_or(""),
                    source.url
                );
            }
        }
    }
}
