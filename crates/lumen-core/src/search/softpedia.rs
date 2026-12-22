// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use regex::Regex;
use reqwest::Client;
use scraper::{Html, Selector};
use urlencoding;

pub struct SoftpediaProvider;

fn decode_entities(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

fn extract_tag(block: &str, tag: &str) -> Option<String> {
    let pattern = format!(r"(?s)<{tag}>(.*?)</{tag}>");
    let regex = Regex::new(&pattern).ok()?;
    let value = regex.captures(block)?.get(1)?.as_str();
    let value = value
        .replace("<![CDATA[", "")
        .replace("]]>", "");
    Some(decode_entities(value.trim()))
}

/// Parse the Softpedia RSS feed and keep entries matching all query tokens.
/// Softpedia's HTML search page sits behind Cloudflare, but the official
/// `backend.xml` feed is served directly and lists the latest Windows apps.
fn parse_feed(xml: &str, query: &str) -> Vec<SearchResult> {
    let tokens: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }

    let Ok(item_regex) = Regex::new(r"(?s)<item>(.*?)</item>") else {
        return Vec::new();
    };
    let title_suffix = Regex::new(r"\s*\([^)]*\)\s*$").ok();

    let mut results = Vec::new();
    for capture in item_regex.captures_iter(xml) {
        let block = capture.get(1).map(|m| m.as_str()).unwrap_or("");
        let Some(title_raw) = extract_tag(block, "title") else {
            continue;
        };
        let Some(link) = extract_tag(block, "link") else {
            continue;
        };
        if link.trim().is_empty() {
            continue;
        }

        let description = extract_tag(block, "description").unwrap_or_default();
        let category = extract_tag(block, "category").unwrap_or_default();

        let haystack = format!("{} {} {}", title_raw, description, category).to_lowercase();
        if !tokens.iter().all(|token| haystack.contains(token)) {
            continue;
        }

        let title = title_suffix
            .as_ref()
            .map(|re| re.replace(&title_raw, "").trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or(title_raw);

        let desc = if description.trim().is_empty() {
            category.trim().to_string()
        } else if category.trim().is_empty() {
            description.trim().to_string()
        } else {
            format!("{} · {}", category.trim(), description.trim())
        };

        results.push(SearchResult {
            id: format!("softpedia-{}", link.trim()),
            title,
            url: link.trim().to_string(),
            source: "Softpedia".into(),
            category: "app".into(),
            size: None,
            seeders: None,
            risk: "safe".into(),
            description: (!desc.is_empty()).then_some(desc),
            thumbnail: None,
            score: 0.0,
            trust: TrustLevel::Verified,
            fork: false,
            rating: 3,
        });

        if results.len() >= 10 {
            break;
        }
    }
    results
}

#[async_trait]
impl SearchProvider for SoftpediaProvider {
    fn name(&self) -> &str {
        "Softpedia"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // Try the HTML search first if Softpedia decides to serve it.
        let url = format!(
            "https://www.softpedia.com/dyn-search.php?search_term={}",
            urlencoding::encode(query)
        );

        if let Ok(resp) = client
            .get(&url)
            .header("Accept", "text/html,application/xhtml+xml")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    let mut results = Vec::new();
                    // Parse the usual result cards; if the markup changes,
                    // the RSS fallback below still produces results.
                    let document = Html::parse_document(&body);
                    let link_sel = Selector::parse("h3 a").ok();
                    if let (Ok(item_sel), Some(link_sel)) =
                        (Selector::parse(".search-result-item"), link_sel)
                    {
                        for element in document.select(&item_sel).take(10) {
                            let Some(link) = element.select(&link_sel).next() else {
                                continue;
                            };
                            let title = link.text().collect::<Vec<_>>().join(" ").trim().to_string();
                            let href = link.value().attr("href").unwrap_or("");
                            if title.is_empty() || href.is_empty() {
                                continue;
                            }
                            let full_url = if href.starts_with("http") {
                                href.to_string()
                            } else {
                                format!("https://www.softpedia.com{}", href)
                            };
                            results.push(SearchResult {
                                id: format!("softpedia-{full_url}"),
                                title,
                                url: full_url,
                                source: "Softpedia".into(),
                                category: "app".into(),
                                size: None,
                                seeders: None,
                                risk: "safe".into(),
                                description: Some("Softpedia catalog".into()),
                                thumbnail: None,
                                score: 0.0,
                                trust: TrustLevel::Verified,
                                fork: false,
                                rating: 3,
                            });
                        }
                    }
                    if !results.is_empty() {
                        return Ok(results);
                    }
                }
            }
        }

        // Cloudflare-protected search page: fall back to the official RSS
        // feed and filter its entries locally.
        let resp = client
            .get("https://www.softpedia.com/backend.xml")
            .header("Accept", "application/rss+xml, application/xml, text/xml")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        let xml = resp.text().await.map_err(|e| e.to_string())?;
        Ok(parse_feed(&xml, query))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_feed_entries_by_query() {
        let feed = r#"<rss><channel>
            <item>
                <title>VLC Media Player 3.0.21 (Freeware)</title>
                <link>https://www.softpedia.com/get/Multimedia/Video/Video-Players/VLC.shtml</link>
                <description>Cross-platform media player</description>
                <category>Video Players</category>
            </item>
            <item>
                <title>Notepad++ 8.6</title>
                <link>https://www.softpedia.com/get/Programming/Editors/Notepad.shtml</link>
                <description>Text editor</description>
                <category>Editors</category>
            </item>
        </channel></rss>"#;
        let results = parse_feed(feed, "vlc");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "VLC Media Player 3.0.21");
        assert_eq!(results[0].source, "Softpedia");
    }

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_softpedia_search() {
        let provider = SoftpediaProvider;
        let client = Client::new();
        // The feed is a rolling update list; "firefox" may or may not be in
        // the latest 100 entries, so only require that the call succeeds.
        let _results = provider.search("vlc", &client).await.unwrap();
    }
}
