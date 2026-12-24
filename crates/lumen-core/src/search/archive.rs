// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

pub struct ArchiveProvider;

#[derive(Deserialize)]
struct ArchiveResponse {
    response: ArchiveResponseInner,
}

#[derive(Deserialize)]
struct ArchiveResponseInner {
    docs: Vec<ArchiveDoc>,
}

#[derive(Deserialize)]
struct ArchiveDoc {
    identifier: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    mediatype: String,
    #[serde(default)]
    description: Option<serde_json::Value>,
    #[serde(default)]
    creator: Option<serde_json::Value>,
    #[serde(default)]
    downloads: Option<u64>,
}

fn json_to_string(v: &Option<serde_json::Value>) -> String {
    match v {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .filter_map(|x| x.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

fn map_category(mediatype: &str, title: &str, description: &str) -> &'static str {
    match mediatype {
        "movies" | "video" => "video",
        "audio" | "etree" => "audio",
        "texts" | "text" => "document",
        "software" | "applications" => {
            if super::category::looks_like_game(title) || super::category::looks_like_game(description) {
                "game"
            } else {
                "app"
            }
        }
        "games" | "game" => "game",
        "image" => "image",
        "data" => "document",
        _ if super::category::looks_like_game(title) => "game",
        _ => "other",
    }
}

#[async_trait]
impl SearchProvider for ArchiveProvider {
    fn name(&self) -> &str {
        "Archive.org"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://archive.org/advancedsearch.php?q={}&fl[]=identifier&fl[]=title&fl[]=mediatype&fl[]=downloads&fl[]=description&fl[]=creator&rows=40&output=json",
            urlencoding::encode(query)
        );

        let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("Archive API error: {}", resp.status()));
        }

        let data: ArchiveResponse = resp.json().await.map_err(|e| e.to_string())?;

        Ok(data
            .response
            .docs
            .into_iter()
            .map(|doc| {
                let creator = json_to_string(&doc.creator);
                let description = json_to_string(&doc.description);
                let description = if description.is_empty() {
                    creator
                } else if creator.is_empty() {
                    description
                } else {
                    format!("{} — {}", creator, description)
                };
                let title = if doc.title.is_empty() {
                    doc.identifier.clone()
                } else {
                    doc.title.clone()
                };
                let category = map_category(&doc.mediatype, &title, &description);

                SearchResult {
                    id: format!("archive-{}", doc.identifier),
                    title,
                    url: format!("https://archive.org/download/{}", doc.identifier),
                    source: "Archive.org".into(),
                    category: category.into(),
                    size: None,
                    seeders: doc.downloads.map(|d| d.min(u32::MAX as u64) as u32),
                    risk: "safe".into(),
                    description: Some(description),
                    thumbnail: Some(format!(
                        "https://archive.org/services/img/{}",
                        doc.identifier
                    )),
                    score: 0.0,
                    trust: TrustLevel::Verified,
                    fork: false,
                    rating: 3,
                }
            })
            .collect())
    }
}
