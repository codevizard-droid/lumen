use crate::models::SearchResult;
use crate::ranking::score_result;
use async_trait::async_trait;
use reqwest::Client;

pub mod archive;
pub mod github;
pub mod torrent;
pub mod web;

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
                Box::new(github::GithubProvider),
                Box::new(archive::ArchiveProvider),
                Box::new(torrent::TorrentProvider),
                Box::new(web::WebProvider),
            ],
        }
    }

    pub async fn search(&self, query: &str, _category: Option<&str>) -> Vec<SearchResult> {
        let client = Client::builder()
            .user_agent(
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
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

        all.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        all.truncate(150);
        all
    }
}
