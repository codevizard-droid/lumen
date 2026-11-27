use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use crate::security::assess_risk;
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

pub struct GithubProvider;

#[derive(Deserialize)]
struct GhResponse {
    items: Vec<GhItem>,
}

#[derive(Deserialize)]
struct GhItem {
    full_name: String,
    html_url: String,
    description: Option<String>,
    stargazers_count: u64,
    language: Option<String>,
    owner: GhOwner,
    size: u64,
    #[serde(default)]
    fork: bool,
}

#[derive(Deserialize)]
struct GhOwner {
    avatar_url: String,
}

async fn fetch(client: &Client, url: &str) -> Result<Vec<GhItem>, String> {
    let resp = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API error: {}", resp.status()));
    }

    let data: GhResponse = resp.json().await.map_err(|e| e.to_string())?;
    Ok(data.items)
}

#[async_trait]
impl SearchProvider for GithubProvider {
    fn name(&self) -> &str {
        "GitHub"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let encoded = urlencoding::encode(query);
        // Two complementary queries: the broad one finds projects that describe
        // themselves with the term, the `in:name` one finds the product's own
        // repositories and its add-ons (`electron-forge`, `electron-builder`).
        let broad = format!(
            "https://api.github.com/search/repositories?q={encoded}&sort=stars&order=desc&per_page=15"
        );
        let named = format!(
            "https://api.github.com/search/repositories?q={encoded}+in%3Aname&sort=stars&order=desc&per_page=15"
        );

        let (broad, named) = match (fetch(client, &broad).await, fetch(client, &named).await) {
            (Ok(broad), Ok(named)) => (broad, named),
            (Ok(broad), Err(_)) => (broad, Vec::new()),
            (Err(_), Ok(named)) => (Vec::new(), named),
            (Err(broad), Err(named)) => {
                return Err(format!("{broad}; {named}"));
            }
        };

        let mut seen = std::collections::HashSet::new();
        let items: Vec<GhItem> = broad
            .into_iter()
            .chain(named)
            .filter(|item| seen.insert(item.full_name.clone()))
            .collect();

        Ok(items
            .into_iter()
            .map(|item| {
                let risk = assess_risk(&item.full_name, &item.html_url, "GitHub");
                let lang = item
                    .language
                    .map(|l| format!(" · {}", l))
                    .unwrap_or_default();
                let desc = format!(
                    "{}{} · ★ {}",
                    item.description.unwrap_or_default(),
                    lang,
                    item.stargazers_count
                );

                SearchResult {
                    id: format!("gh-{}", item.full_name),
                    title: item.full_name.clone(),
                    url: item.html_url.clone(),
                    source: "GitHub".into(),
                    category: "app".into(),
                    size: Some(item.size * 1024),
                    seeders: None,
                    risk,
                    description: Some(desc),
                    thumbnail: Some(item.owner.avatar_url),
                    score: 0.0,
                    trust: TrustLevel::Official,
                    fork: item.fork,
                    rating: 5,
                }
            })
            .collect())
    }
}
