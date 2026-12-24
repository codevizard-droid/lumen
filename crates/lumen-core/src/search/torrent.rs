// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

pub struct TorrentProvider;

#[derive(Deserialize)]
struct TorrentItem {
    id: String,
    name: String,
    info_hash: String,
    leechers: String,
    seeders: String,
    size: String,
    category: String,
}

fn map_category(cat: &str) -> &'static str {
    match cat {
        c if c.starts_with('1') => "audio",
        c if c.starts_with('2') => "video",
        c if c.starts_with('3') => "app",
        // The Pirate Bay category 4 is "Games" (4xx: PC, Mac, PS, Xbox, …).
        c if c.starts_with('4') => "game",
        c if c.starts_with('5') => "other",
        _ => "other",
    }
}

#[async_trait]
impl SearchProvider for TorrentProvider {
    fn name(&self) -> &str {
        "Torrent"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!("https://apibay.org/q.php?q={}", urlencoding::encode(query));

        let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("Torrent API error: {}", resp.status()));
        }

        let data: Vec<TorrentItem> = resp.json().await.map_err(|e| e.to_string())?;

        Ok(data
            .into_iter()
            .filter(|item| item.id != "0" && !item.name.is_empty())
            .map(|item| {
                let size = item.size.parse::<u64>().unwrap_or(0);
                let seeders = item.seeders.parse::<u32>().unwrap_or(0);
                let leechers = item.leechers.parse::<u32>().unwrap_or(0);
                let magnet = format!(
                    "magnet:?xt=urn:btih:{}&dn={}",
                    item.info_hash,
                    urlencoding::encode(&item.name)
                );

                SearchResult {
                    id: format!("torrent-{}", item.id),
                    title: item.name.clone(),
                    url: magnet,
                    source: "Torrent".into(),
                    category: map_category(&item.category).into(),
                    size: Some(size),
                    seeders: Some(seeders),
                    risk: "caution".into(),
                    description: Some(format!(
                        "Seeders: {} · Leechers: {} · Unofficial source",
                        seeders, leechers
                    )),
                    thumbnail: None,
                    score: 0.0,
                    trust: TrustLevel::Community,
                    fork: false,
                    rating: 2,
                }
            })
            .collect())
    }
}
