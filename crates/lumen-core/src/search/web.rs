// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use super::category::category_for_url;
use crate::models::{SearchResult, TrustLevel};
use crate::resolver::is_direct_file;
use async_trait::async_trait;
use reqwest::Client;
use scraper::{Html, Selector};
use std::time::Duration;

pub struct WebProvider;

fn web_result(
    query: &str,
    url: String,
    category: &str,
    description: Option<String>,
    size: Option<u64>,
) -> SearchResult {
    SearchResult {
        id: format!("web-{}", uuid::Uuid::new_v4()),
        title: query.to_string(),
        url,
        source: "Web".into(),
        category: category.to_string(),
        size,
        seeders: None,
        risk: "safe".into(),
        description,
        thumbnail: None,
        score: 0.0,
        trust: TrustLevel::Community,
        fork: false,
        rating: 2,
    }
}

fn extract_real_url(href: &str) -> String {
    if let Some(rest) = href.strip_prefix("//duckduckgo.com/l/?uddg=") {
        if let Some(encoded) = rest.split('&').next() {
            if let Ok(decoded) = urlencoding::decode(encoded) {
                return decoded.into_owned();
            }
        }
    }
    if href.starts_with("http://") || href.starts_with("https://") {
        href.to_string()
    } else if href.starts_with("//") {
        format!("https:{}", href)
    } else if href.starts_with('/') {
        format!("https://duckduckgo.com{}", href)
    } else {
        href.to_string()
    }
}

/// Parse DuckDuckGo HTML results into owned `(url, snippet)` pairs. Kept in a
/// separate non-async function so the non-`Send` scraper DOM is dropped before
/// any `.await` in the provider.
fn duckduckgo_entries(html: &str) -> Vec<(String, String)> {
    let document = Html::parse_document(html);
    let result_sel = Selector::parse(".result").unwrap();
    let link_sel = Selector::parse("a.result__a").unwrap();
    let snippet_sel = Selector::parse(".result__snippet").unwrap();
    let mut entries = Vec::new();
    for element in document.select(&result_sel) {
        let Some(link) = element.select(&link_sel).next() else {
            continue;
        };
        let href = link.value().attr("href").unwrap_or("");
        if href.is_empty() {
            continue;
        }
        let url = extract_real_url(href);
        let description = element
            .select(&snippet_sel)
            .next()
            .map(|s| s.text().collect::<Vec<_>>().join(" ").trim().to_string())
            .unwrap_or_default();
        entries.push((url, description));
    }
    entries
}

/// DNS results from Bing's RSS endpoint. Bing returns a small RSS document for
/// `format=rss`, which is far more stable than scraping its HTML.
fn bing_rss_entries(xml: &str) -> Vec<(String, String)> {
    let item_re = regex::Regex::new(r"(?is)<item>(.*?)</item>").unwrap();
    let title_re = regex::Regex::new(r"(?is)<title>(.*?)</title>").unwrap();
    let link_re = regex::Regex::new(r"(?is)<link>(.*?)</link>").unwrap();
    let desc_re = regex::Regex::new(r"(?is)<description>(.*?)</description>").unwrap();
    let clean = |text: &str| {
        text.replace("<![CDATA[", "")
            .replace("]]>", "")
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .trim()
            .to_string()
    };
    let mut entries = Vec::new();
    for item in item_re.captures_iter(xml) {
        let body = &item[1];
        let Some(link) = link_re.captures(body).map(|c| clean(&c[1])) else {
            continue;
        };
        if !link.starts_with("http://") && !link.starts_with("https://") {
            continue;
        }
        let title = title_re
            .captures(body)
            .map(|c| clean(&c[1]))
            .unwrap_or_default();
        let description = desc_re
            .captures(body)
            .map(|c| clean(&c[1]))
            .unwrap_or_default();
        let description = if description.is_empty() {
            title
        } else {
            format!("{title} — {description}")
        };
        entries.push((link, description));
    }
    entries
}

/// Parse a SearXNG JSON response (`LUMEN_SEARXNG_URL`).
fn searx_entries(body: &str) -> Vec<(String, String)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    value
        .get("results")
        .and_then(|v| v.as_array())
        .map(|results| {
            results
                .iter()
                .filter_map(|result| {
                    let url = result.get("url")?.as_str()?.to_string();
                    if !url.starts_with("http://") && !url.starts_with("https://") {
                        return None;
                    }
                    let title = result
                        .get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let content = result
                        .get("content")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let description = if content.is_empty() {
                        title
                    } else if title.is_empty() {
                        content
                    } else {
                        format!("{title} — {content}")
                    };
                    Some((url, description))
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn fetch_duckduckgo(
    client: &Client,
    query: &str,
) -> Result<Vec<(String, String)>, String> {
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
        return Err(format!("DuckDuckGo error: {}", resp.status()));
    }
    let html = resp.text().await.map_err(|e| e.to_string())?;
    Ok(duckduckgo_entries(&html))
}

async fn fetch_bing(client: &Client, query: &str) -> Result<Vec<(String, String)>, String> {
    let url = format!(
        "https://www.bing.com/search?format=rss&q={}",
        urlencoding::encode(query)
    );
    let resp = client
        .get(&url)
        .header("Accept", "application/rss+xml,application/xml,text/xml")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Bing error: {}", resp.status()));
    }
    let xml = resp.text().await.map_err(|e| e.to_string())?;
    Ok(bing_rss_entries(&xml))
}

static CONFIGURED_SEARXNG: std::sync::OnceLock<std::sync::RwLock<String>> =
    std::sync::OnceLock::new();

/// Set the SearXNG base URL from Settings (empty disables the fallback).
pub fn set_searxng_url(url: Option<String>) {
    let value = url
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .unwrap_or_default();
    let lock = CONFIGURED_SEARXNG.get_or_init(|| std::sync::RwLock::new(String::new()));
    if let Ok(mut guard) = lock.write() {
        *guard = value;
    }
}

fn searxng_url() -> Option<String> {
    if let Ok(value) = std::env::var("LUMEN_SEARXNG_URL") {
        if !value.trim().is_empty() {
            return Some(value.trim().trim_end_matches('/').to_string());
        }
    }
    CONFIGURED_SEARXNG
        .get()
        .and_then(|lock| lock.read().ok().map(|guard| guard.clone()))
        .filter(|value| !value.is_empty())
}

async fn fetch_searx(client: &Client, base: &str, query: &str) -> Result<Vec<(String, String)>, String> {
    let base = base.trim_end_matches('/');
    let url = format!("{base}/search?q={}&format=json", urlencoding::encode(query));
    let resp = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("SearXNG error: {}", resp.status()));
    }
    let body = resp.text().await.map_err(|e| e.to_string())?;
    Ok(searx_entries(&body))
}

#[async_trait]
impl SearchProvider for WebProvider {
    fn name(&self) -> &str {
        "Web"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // Primary: DuckDuckGo HTML. Fallbacks: an optional SearXNG instance
        // and Bing's RSS endpoint, so one provider outage does not empty the
        // web results.
        let mut entries = fetch_duckduckgo(client, query).await.unwrap_or_default();
        if entries.is_empty() {
            if let Some(base) = searxng_url() {
                entries = fetch_searx(client, &base, query).await.unwrap_or_default();
            }
        }
        if entries.is_empty() {
            entries = fetch_bing(client, query).await.unwrap_or_default();
        }
        if entries.is_empty() {
            return Err("Web search returned no usable results".to_string());
        }

        let mut results = Vec::new();
        // Non-direct pages are fetched after the result loop, bounded, so the
        // provider never waits on more than a few slow sites.
        let mut page_candidates: Vec<(String, String)> = Vec::new();
        let mut gallery_candidates: Vec<(String, String)> = Vec::new();
        let mut playlist_candidates: Vec<(String, String)> = Vec::new();
        const MAX_PAGE_CANDIDATES: usize = 3;
        const MAX_GALLERY_CANDIDATES: usize = 3;
        const MAX_PLAYLIST_CANDIDATES: usize = 2;
        const MAX_FILES_PER_PAGE_RESULT: usize = 6;

        for (url, description) in entries {
            // Direct files are offered as before.
            if is_direct_file(&url) {
                let category = category_for_url(&url);
                results.push(web_result(
                    query,
                    url,
                    category,
                    (!description.is_empty()).then_some(description),
                    None,
                ));
                continue;
            }

            // Media pages (YouTube, Vimeo, SoundCloud, …) are not direct
            // files, but yt-dlp can download them when it is installed.
            // Playlists/channels are expanded into individual items below.
            if crate::ytdlp::is_available() && crate::ytdlp::supports_url(&url) {
                if crate::ytdlp::is_playlist_url(&url) {
                    if playlist_candidates.len() < MAX_PLAYLIST_CANDIDATES {
                        playlist_candidates.push((url, description));
                    }
                } else {
                    let category = category_for_url(&url);
                    results.push(web_result(
                        query,
                        url,
                        category,
                        (!description.is_empty()).then_some(description),
                        None,
                    ));
                }
                continue;
            }

            // Image galleries supported by gallery-dl.
            if crate::gallerydl::is_available()
                && crate::gallerydl::supports_url(&url)
                && gallery_candidates.len() < MAX_GALLERY_CANDIDATES
            {
                gallery_candidates.push((url, description));
                continue;
            }

            // Any other HTML page may still link to downloadable files; the
            // native page extractor will look for them below.
            if matches!(reqwest::Url::parse(&url).ok().map(|u| u.scheme().to_string()).as_deref(), Some("http" | "https"))
                && page_candidates.len() < MAX_PAGE_CANDIDATES
            {
                page_candidates.push((url, description));
            }
        }

        // Expand media playlists/channels into individual item URLs.
        let playlist_jobs = playlist_candidates.into_iter().map(|(url, description)| async move {
            let urls = tokio::time::timeout(
                Duration::from_secs(6),
                crate::ytdlp::list_playlist_urls(&url, 8),
            )
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_else(|| vec![url]);
            (description, urls)
        });
        for (description, urls) in futures_util::future::join_all(playlist_jobs).await {
            for item_url in urls {
                let category = category_for_url(&item_url);
                results.push(web_result(
                    query,
                    item_url,
                    category,
                    (!description.is_empty()).then_some(description.clone()),
                    None,
                ));
            }
        }

        // Expand image galleries through the optional gallery-dl CLI.
        let gallery_jobs = gallery_candidates.into_iter().map(|(url, description)| async move {
                let urls = tokio::time::timeout(
                    Duration::from_secs(6),
                    crate::gallerydl::list_urls(&url, 8),
                )
                .await
                .ok()
                .and_then(|r| r.ok())
                .unwrap_or_default();
                (url, description, urls)
            });
        for (_page, description, urls) in futures_util::future::join_all(gallery_jobs).await {
            for image_url in urls {
                let category = category_for_url(&image_url);
                results.push(web_result(
                    query,
                    image_url,
                    category,
                    (!description.is_empty()).then_some(description.clone()),
                    None,
                ));
            }
        }

        // Fetch the remaining candidate pages and extract the files they offer.
        let page_jobs = page_candidates.into_iter().map(|(url, description)| {
            let client = client.clone();
            async move {
                let files = tokio::time::timeout(
                    Duration::from_secs(6),
                    crate::page::extract_files(&client, &url),
                )
                .await
                .ok()
                .and_then(|r| r.ok())
                .unwrap_or_default();
                (url, description, files)
            }
        });
        for (_page_url, description, files) in futures_util::future::join_all(page_jobs).await {
            for file in files.into_iter().take(MAX_FILES_PER_PAGE_RESULT) {
                let category = category_for_url(&file.url);
                let detail = if file.filename.is_empty() || file.filename == "download" {
                    (!description.is_empty()).then_some(description.clone())
                } else {
                    Some(file.filename.clone())
                };
                results.push(web_result(query, file.url, category, detail, file.size));
            }
        }

        results.truncate(40);
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bing_rss_items() {
        let xml = r#"<?xml version="1.0"?><rss><channel>
            <item><title>Tool &amp; Co</title><link>https://example.test/download/tool.exe</link><description>Download tool</description></item>
            <item><title>No link</title><description>x</description></item>
        </channel></rss>"#;
        let entries = bing_rss_entries(xml);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "https://example.test/download/tool.exe");
        assert!(entries[0].1.contains("Tool & Co"));
    }

    #[test]
    fn parses_searx_json() {
        let body = r#"{"results":[{"url":"https://example.test/app.zip","title":"App","content":"desc"}]}"#;
        let entries = searx_entries(body);
        assert_eq!(entries, vec![("https://example.test/app.zip".to_string(), "App — desc".to_string())]);
    }

    #[test]
    fn parses_duckduckgo_html() {
        let html = r#"<div class="result"><a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.test%2Fa.zip">A</a><a class="result__snippet">snippet</a></div>"#;
        let entries = duckduckgo_entries(html);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "https://example.test/a.zip");
    }
}
