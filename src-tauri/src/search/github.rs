use super::SearchProvider;
use crate::models::SearchResult;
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
}

#[derive(Deserialize)]
struct GhOwner {
    avatar_url: String,
}

#[async_trait]
impl SearchProvider for GithubProvider {
    fn name(&self) -> &str {
        "GitHub"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://api.github.com/search/repositories?q={}&sort=stars&order=desc&per_page=15",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("GitHub API error: {}", resp.status()));
        }

        let data: GhResponse = resp.json().await.map_err(|e| e.to_string())?;

        Ok(data
            .items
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
                }
            })
            .collect())
    }
}
