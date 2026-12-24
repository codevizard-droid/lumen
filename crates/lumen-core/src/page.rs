// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Native file extraction from web pages.
//!
//! Many download pages expose their files as ordinary `<a href>` links, media
//! tags or bare URLs in the page text. Lumen fetches such a page, extracts the
//! offered file links, resolves relative URLs, filters out page furniture
//! (stylesheets, scripts, fonts, icons), and probes extensionless links to see
//! whether the server serves an attachment (`Content-Disposition`).
//!
//! This handles static HTML without JavaScript. Script-rendered links and
//! hoster pages that require interaction remain the job of site-specific
//! providers (or the optional `yt-dlp` / `gallery-dl` engines).
//!
//! The extraction rules follow the approach of Fetchlumo/Jyroxa's LinkGrabber
//! (MIT): offered tags only, Open Graph media, visible-text URLs, same-host
//! `<include-fragment>` expansion, and a bounded probe of extensionless links.

use futures_util::stream::{self, StreamExt};
use regex::Regex;
use reqwest::Client;
use reqwest::Url;
use scraper::{Html, Selector};
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Duration;

/// Common downloadable file extensions (lowercase, no dot).
pub const COMMON_EXTENSIONS: &[&str] = &[
    "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "iso", "exe", "msi", "dmg", "pkg", "deb",
    "rpm", "apk", "appimage", "bin", "img", "mp4", "mkv", "avi", "mov", "webm", "flv", "wmv",
    "m4v", "mp3", "flac", "wav", "aac", "ogg", "opus", "m4a", "pdf", "epub", "mobi", "doc",
    "docx", "xls", "xlsx", "ppt", "pptx", "csv", "jpg", "jpeg", "png", "gif", "webp", "svg",
    "torrent", "dat", "zst", "lz", "lzma", "lz4", "cab", "jar", "whl", "nupkg", "vsix", "xpi",
    "crx", "ipa", "aab", "msix", "appx", "srt", "vtt", "m3u8", "mpd", "3gp", "wma", "aiff",
    "heic", "tif", "tiff", "minds",
];

/// Page furniture that must never be offered as a download.
const PAGE_ASSET_EXTENSIONS: &[&str] = &[
    "css", "js", "mjs", "map", "woff", "woff2", "ttf", "otf", "eot", "ico", "json", "xml",
    "webmanifest", "rss", "atom",
];

/// How many extensionless links may be probed per page.
const MAX_EXTENSIONLESS_PROBES: usize = 24;

/// Maximum files returned for one page.
pub const MAX_FILES_PER_PAGE: usize = 24;

/// A file discovered on a web page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageFile {
    pub url: String,
    pub filename: String,
    pub size: Option<u64>,
    pub content_type: Option<String>,
}

fn attr_selector() -> Selector {
    Selector::parse(
        "a[href], area[href], a[data-href], source[src], video[src], audio[src], \
         embed[src], track[src], object[data], include-fragment[src]",
    )
    .expect("valid selector")
}

fn meta_selector() -> Selector {
    Selector::parse("meta[property], meta[name]").expect("valid selector")
}

fn bare_url_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let exts = COMMON_EXTENSIONS.join("|");
        Regex::new(&format!(
            r#"(?i)https?://[^\s"'<>\)\]]+\.(?:{exts})(?:\?[^\s"'<>\)\]]*)?"#
        ))
        .unwrap()
    })
}

fn block_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?is)<!--.*?-->|<script\b.*?</script\s*>|<style\b.*?</style\s*>|<noscript\b.*?</noscript\s*>|<template\b.*?</template\s*>",
        )
        .unwrap()
    })
}

fn tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<[^>]*>").unwrap())
}

fn is_template_placeholder(raw: &str) -> bool {
    raw.contains('{')
        || raw.contains('}')
        || raw.contains("${")
        || raw.to_ascii_lowercase().contains("%7b")
        || raw.to_ascii_lowercase().contains("%7d")
}

fn has_real_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_' || c == ':')
        && !host.starts_with('.')
        && !host.contains("..")
}

fn push_link(
    base: Option<&Url>,
    raw: &str,
    seen: &mut HashSet<String>,
    out: &mut Vec<String>,
) {
    if let Some(url) = resolve_link(base, raw) {
        if seen.insert(url.clone()) {
            out.push(url);
        }
    }
}

/// Make a raw link absolute against `base` and discard non-web/template links.
fn resolve_link(base: Option<&Url>, raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty()
        || raw.starts_with('#')
        || raw.starts_with("javascript:")
        || raw.starts_with("data:")
        || raw.starts_with("mailto:")
        || is_template_placeholder(raw)
    {
        return None;
    }
    let parsed = match Url::parse(raw) {
        Ok(url) => url,
        Err(_) => base?.join(raw).ok()?,
    };
    if !matches!(parsed.scheme(), "http" | "https") || !has_real_host(&parsed) {
        return None;
    }
    Some(parsed.to_string())
}

/// Extract links that the page *offers* to the visitor: anchors, media tags,
/// `og:video`/`og:audio`, visible-text bare file URLs, and same-host
/// `<include-fragment>` endpoints (GitHub releases use them lazily).
pub fn extract_page_links(base: Option<&Url>, html: &str) -> (Vec<String>, Vec<String>) {
    let document = Html::parse_document(html);
    let mut seen = HashSet::new();
    let mut links = Vec::new();
    let mut fragments = Vec::new();
    let base_host = base.and_then(|b| b.host_str().map(str::to_string));

    let attr_sel = attr_selector();
    for element in document.select(&attr_sel) {
        let tag = element.value().name().to_ascii_lowercase();
        if tag == "include-fragment" {
            if let Some(src) = element.value().attr("src") {
                if let Some(url) = resolve_link(base, src) {
                    let same_host = Url::parse(&url)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string))
                        == base_host;
                    if same_host && seen.insert(url.clone()) {
                        fragments.push(url);
                    }
                }
            }
            continue;
        }
        for attr in ["href", "data-href", "src", "data"] {
            if let Some(value) = element.value().attr(attr) {
                push_link(base, value, &mut seen, &mut links);
            }
        }
    }

    let meta_sel = meta_selector();
    for element in document.select(&meta_sel) {
        let key = element
            .value()
            .attr("property")
            .or_else(|| element.value().attr("name"))
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(
            key.as_str(),
            "og:video" | "og:video:url" | "og:video:secure_url" | "og:audio" | "og:audio:url" | "og:audio:secure_url"
        ) {
            if let Some(content) = element.value().attr("content") {
                push_link(base, content, &mut seen, &mut links);
            }
        }
    }

    // Bare file URLs in visible text (for example a `<pre>` mirror list).
    let without_blocks = block_re().replace_all(html, " ");
    let text = tag_re().replace_all(&without_blocks, " ");
    for m in bare_url_re().find_iter(&text) {
        let raw = m.as_str().replace("&amp;", "&");
        push_link(base, &raw, &mut seen, &mut links);
    }

    (links, fragments)
}

fn url_extension(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let name = parsed.path_segments()?.next_back()?.to_string();
    let name = urlencoding::decode(&name).ok()?;
    name.rsplit_once('.').map(|(_, ext)| ext.to_lowercase())
}

/// Whether the URL path ends in a common downloadable file extension.
pub fn looks_like_file(url: &str) -> bool {
    url_extension(url)
        .map(|ext| COMMON_EXTENSIONS.contains(&ext.as_str()))
        .unwrap_or(false)
}

fn has_asset_extension(url: &str) -> bool {
    url_extension(url)
        .map(|ext| PAGE_ASSET_EXTENSIONS.contains(&ext.as_str()))
        .unwrap_or(false)
}

fn has_page_extension(url: &str) -> bool {
    url_extension(url)
        .map(|ext| {
            matches!(
                ext.as_str(),
                "html" | "htm" | "shtml" | "xhtml" | "php" | "asp" | "aspx" | "jsp"
            )
        })
        .unwrap_or(false)
}

fn is_same_page(link: &str, page: &str) -> bool {
    match (Url::parse(link), Url::parse(page)) {
        (Ok(a), Ok(b)) => {
            a.host_str() == b.host_str()
                && a.path().trim_end_matches('/') == b.path().trim_end_matches('/')
        }
        _ => false,
    }
}

fn is_html_mime(mime: Option<&str>) -> bool {
    mime.map(|value| {
        let value = value.split(';').next().unwrap_or("").trim();
        value.eq_ignore_ascii_case("text/html") || value.eq_ignore_ascii_case("application/xhtml+xml")
    })
    .unwrap_or(false)
}

fn filename_from_url(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| {
            let name = u.path_segments()?.next_back()?.to_string();
            urlencoding::decode(&name).ok().map(|s| s.into_owned())
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "download".to_string())
}

fn filename_from_disposition(header: &str) -> Option<String> {
    let lower = header.to_ascii_lowercase();
    let find_value = |key: &str| -> Option<String> {
        let start = lower.find(key)? + key.len();
        let rest = header[start..].trim_start();
        let rest = rest.strip_suffix(';').unwrap_or(rest).trim();
        let value = if let Some(stripped) = rest.strip_prefix('"') {
            stripped.split('"').next().unwrap_or("")
        } else {
            rest.split(';').next().unwrap_or("").trim()
        };
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        let value = if key == "filename*=" {
            value.split_once("''").map(|(_, rest)| rest).unwrap_or(value)
        } else {
            value
        };
        let decoded = urlencoding::decode(value).unwrap_or_else(|_| value.into());
        let decoded = decoded.as_ref();
        Some(
            decoded
                .rsplit('/')
                .next()
                .unwrap_or(decoded)
                .to_string(),
        )
    };
    find_value("filename*=").or_else(|| find_value("filename="))
}

fn content_type_header(resp: &reqwest::Response) -> Option<String> {
    resp.headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_string())
}

async fn probe(client: &Client, url: &str) -> Option<PageFile> {
    let head = tokio::time::timeout(Duration::from_secs(4), client.head(url).send())
        .await
        .ok()
        .and_then(|r| r.ok());
    let response = match head {
        Some(resp) if resp.status().is_success() => resp,
        _ => tokio::time::timeout(
            Duration::from_secs(4),
            client
                .get(url)
                .header(reqwest::header::RANGE, "bytes=0-0")
                .send(),
        )
        .await
        .ok()
        .and_then(|r| r.ok())
        .filter(|r| r.status().is_success())?,
    };

    let final_url = response.url().to_string();
    let content_type = content_type_header(&response);
    let size = response
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|size| *size > 1);
    let disposition = response
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let attachment = disposition
        .as_deref()
        .map(|value| value.to_ascii_lowercase().starts_with("attachment"))
        .unwrap_or(false);

    // An extensionless link is only a download when the server says it is a
    // file: an attachment, or a non-HTML/non-asset content type.
    let is_html = is_html_mime(content_type.as_deref());
    let is_asset = content_type
        .as_deref()
        .map(|ct| {
            let ct = ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
            ct.starts_with("text/css")
                || ct.contains("javascript")
                || ct.starts_with("font/")
                || ct == "image/x-icon"
                || ct == "image/vnd.microsoft.icon"
                || ct == "application/manifest+json"
                || ct == "application/json"
                || ct == "application/xml"
                || ct == "text/xml"
        })
        .unwrap_or(false);
    if !attachment && (is_html || is_asset) {
        return None;
    }
    if !attachment && content_type.is_none() && size.is_none() {
        return None;
    }

    let filename = disposition
        .as_deref()
        .and_then(filename_from_disposition)
        .unwrap_or_else(|| filename_from_url(&final_url));

    Some(PageFile {
        url: final_url,
        filename,
        size,
        content_type,
    })
}

/// Extract links from an RSS 2.0 / Atom feed body.
pub fn extract_feed_links(body: &str) -> Vec<String> {
    let lower = body.to_ascii_lowercase();
    let is_feed = lower.contains("<rss") || lower.contains("<feed") || lower.contains("<rdf:rdf");
    if !is_feed {
        return Vec::new();
    }
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    static HREF_RE: OnceLock<Regex> = OnceLock::new();
    static ENCLOSURE_RE: OnceLock<Regex> = OnceLock::new();
    let link_re = LINK_RE.get_or_init(|| {
        Regex::new(r#"(?is)<(?:link|guid[^>]*ispermalink\s*=\s*['"]true['"][^>]*)>\s*(https?://[^<\s]+)\s*<"#).unwrap()
    });
    let href_re = HREF_RE.get_or_init(|| {
        Regex::new(r#"(?is)<link\b[^>]*href\s*=\s*["'](https?://[^"']+)["']"#).unwrap()
    });
    let enclosure_re = ENCLOSURE_RE.get_or_init(|| {
        Regex::new(r#"(?is)<enclosure\b[^>]*url\s*=\s*["'](https?://[^"']+)["']"#).unwrap()
    });
    let mut seen = HashSet::new();
    let mut links = Vec::new();
    for re in [link_re, href_re, enclosure_re] {
        for cap in re.captures_iter(body) {
            if let Some(url) = cap.get(1) {
                let url = url.as_str().replace("&amp;", "&");
                if seen.insert(url.clone()) {
                    links.push(url);
                }
            }
        }
    }
    links
}

fn is_feed_mime(content_type: Option<&str>) -> bool {
    content_type
        .map(|value| {
            let value = value.to_ascii_lowercase();
            value.contains("rss") || value.contains("atom") || value.contains("xml")
        })
        .unwrap_or(false)
}

/// Fetch `page_url`, extract its offered files and return them in page order.
///
/// Direct file links are kept without extra network probes; extensionless
/// links are probed (bounded) so that `Content-Disposition: attachment`
/// downloads are not missed. An HTML page with no extractable files returns an
/// empty list rather than the page itself.
pub async fn extract_files(client: &Client, page_url: &str) -> Result<Vec<PageFile>, String> {
    let base = Url::parse(page_url).map_err(|e| e.to_string())?;
    let response = tokio::time::timeout(Duration::from_secs(8), client.get(base.clone()).send())
        .await
        .map_err(|_| "Page request timed out".to_string())?
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Page returned HTTP {}", response.status()));
    }

    let content_type = content_type_header(&response);
    let disposition = response
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let is_feed = is_feed_mime(content_type.as_deref());
    let is_html = is_html_mime(content_type.as_deref());

    if is_feed || (!is_html && content_type.is_none()) {
        let body = response.text().await.map_err(|e| e.to_string())?;
        let links = extract_feed_links(&body);
        if !links.is_empty() {
            let html = links
                .iter()
                .map(|url| format!("<a href=\"{}\"></a>", url.replace('"', "%22")))
                .collect::<String>();
            return Ok(extract_files_from_html(client, &base, &html).await);
        }
        // Not a feed after all: treat it as a plain non-HTML response below.
        let final_url = base.to_string();
        return Ok(vec![PageFile {
            filename: disposition
                .as_deref()
                .and_then(filename_from_disposition)
                .unwrap_or_else(|| filename_from_url(&final_url)),
            url: final_url,
            size: None,
            content_type,
        }]);
    }

    // A non-HTML response is already the file (even without an extension).
    if !is_html {
        let final_url = response.url().to_string();
        let filename = disposition
            .as_deref()
            .and_then(filename_from_disposition)
            .unwrap_or_else(|| filename_from_url(&final_url));
        let size = response.content_length();
        return Ok(vec![PageFile {
            url: final_url,
            filename,
            size,
            content_type,
        }]);
    }

    let html = response.text().await.map_err(|e| e.to_string())?;
    Ok(extract_files_from_html(client, &base, &html).await)
}

/// Extract files from already fetched HTML (useful for tests and for callers
/// that already have the page body).
pub async fn extract_files_from_html(client: &Client, base: &Url, html: &str) -> Vec<PageFile> {
    let page_url = base.to_string();
    let (mut links, fragments) = extract_page_links(Some(base), html);

    // Expand same-host include-fragments (GitHub release asset lists).
    for fragment in fragments.into_iter().take(4) {
        if let Some(resp) = tokio::time::timeout(Duration::from_secs(5), client.get(&fragment).send())
            .await
            .ok()
            .and_then(|r| r.ok())
        {
            if let Ok(body) = resp.text().await {
                let fragment_base = Url::parse(&fragment).ok();
                let (more, _) = extract_page_links(fragment_base.as_ref(), &body);
                for link in more {
                    if !links.contains(&link) {
                        links.push(link);
                    }
                }
            }
        }
    }

    if looks_like_file(&page_url) && !links.contains(&page_url) {
        links.insert(0, page_url.clone());
    }

    // Keep direct file links, and a bounded number of extensionless links for
    // probing. Never offer assets, other pages or the page itself.
    let mut direct: Vec<String> = Vec::new();
    let mut extensionless: Vec<String> = Vec::new();
    for link in links {
        if link == page_url || is_same_page(&link, &page_url) {
            continue;
        }
        if has_asset_extension(&link) || has_page_extension(&link) {
            continue;
        }
        if looks_like_file(&link) {
            direct.push(link);
        } else if extensionless.len() < MAX_EXTENSIONLESS_PROBES {
            extensionless.push(link);
        }
    }

    let mut files: Vec<PageFile> = direct
        .into_iter()
        .map(|url| PageFile {
            filename: filename_from_url(&url),
            url,
            size: None,
            content_type: None,
        })
        .collect();

    let probed: Vec<Option<PageFile>> = stream::iter(extensionless)
        .map(|url| async move { probe(client, &url).await })
        .buffer_unordered(8)
        .collect()
        .await;
    for file in probed.into_iter().flatten() {
        if file.url == page_url || files.iter().any(|existing| existing.url == file.url) {
            continue;
        }
        files.push(file);
    }

    // Deduplicate by final URL and cap the result.
    let mut seen = HashSet::new();
    files.retain(|file| seen.insert(file.url.clone()));
    files.truncate(MAX_FILES_PER_PAGE);
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_anchors_and_relative_links() {
        let base = Url::parse("https://example.com/dir/page.html").unwrap();
        let html = r##"
            <a href="/files/a.zip">a</a>
            <a href="sub/b.mp4">b</a>
            <a href="https://cdn.example.com/c.pdf">c</a>
            <a href="#frag">frag</a>
            <a href="mailto:x@y.z">mail</a>
            <a href="javascript:void(0)">js</a>
        "##;
        let (links, _) = extract_page_links(Some(&base), html);
        assert!(links.contains(&"https://example.com/files/a.zip".to_string()));
        assert!(links.contains(&"https://example.com/dir/sub/b.mp4".to_string()));
        assert!(links.contains(&"https://cdn.example.com/c.pdf".to_string()));
        assert_eq!(links.len(), 3);
    }

    #[test]
    fn page_furniture_is_ignored() {
        let base = Url::parse("https://example.com/").unwrap();
        let html = r##"
            <link rel="stylesheet" href="/style.css">
            <script src="/app.js"></script>
            <img src="/logo.png">
            <a href="/files/tool.exe">download</a>
            <video><source src="/media/clip.webm"></video>
            <meta property="og:video" content="https://example.com/og.mp4">
        "##;
        let (links, _) = extract_page_links(Some(&base), html);
        assert!(links.contains(&"https://example.com/files/tool.exe".to_string()));
        assert!(links.contains(&"https://example.com/media/clip.webm".to_string()));
        assert!(links.contains(&"https://example.com/og.mp4".to_string()));
        assert!(!links.iter().any(|l| l.ends_with(".css") || l.ends_with(".js") || l.ends_with(".png")));
    }

    #[test]
    fn visible_text_urls_skip_scripts_and_comments() {
        let base = Url::parse("https://example.com/").unwrap();
        let html = r##"
            <script>const u = "https://hidden.example/x.zip";</script>
            <!-- https://old.example/gone.zip -->
            <pre>https://mirror.example/tool-1.0.tar.gz
https://mirror.example/tool-1.0.zip</pre>
        "##;
        let (links, _) = extract_page_links(Some(&base), html);
        assert!(links.contains(&"https://mirror.example/tool-1.0.tar.gz".to_string()));
        assert!(links.contains(&"https://mirror.example/tool-1.0.zip".to_string()));
        assert!(!links.iter().any(|l| l.contains("hidden.example") || l.contains("old.example")));
    }

    #[test]
    fn include_fragments_are_same_host_only() {
        let base = Url::parse("https://github.com/o/r/releases/tag/v1").unwrap();
        let html = r##"
            <include-fragment src="https://github.com/o/r/releases/expanded_assets/v1"></include-fragment>
            <include-fragment src="https://evil.example/x"></include-fragment>
        "##;
        let (_, fragments) = extract_page_links(Some(&base), html);
        assert_eq!(fragments, vec!["https://github.com/o/r/releases/expanded_assets/v1".to_string()]);
    }

    #[test]
    fn content_disposition_filename_is_decoded() {
        assert_eq!(
            filename_from_disposition("attachment; filename=\"My%20Tool.exe\""),
            Some("My Tool.exe".to_string())
        );
        assert_eq!(
            filename_from_disposition("attachment; filename*=UTF-8''tool%20v2.zip"),
            Some("tool v2.zip".to_string())
        );
        assert_eq!(filename_from_disposition("inline"), None);
    }

    #[test]
    fn file_extension_classification() {
        assert!(looks_like_file("https://h.test/x.zip"));
        assert!(looks_like_file("https://h.test/x.tar.gz?token=1"));
        assert!(looks_like_file("https://h.test/save.minds"));
        assert!(!looks_like_file("https://h.test/page"));
        assert!(has_asset_extension("https://h.test/style.css?v=2"));
        assert!(has_page_extension("https://h.test/index.html"));
    }

    #[tokio::test]
    async fn html_extraction_filters_pages_and_keeps_files() {
        // No network is available for example.test; direct links do not need
        // a probe, extensionless ones fail quietly.
        let client = Client::builder()
            .timeout(Duration::from_millis(300))
            .build()
            .unwrap();
        let base = Url::parse("https://example.test/downloads").unwrap();
        let html = r##"
            <a href="/files/app-1.2.exe">Windows</a>
            <a href="/files/app-1.2.tar.gz">Linux</a>
            <a href="/about">About</a>
            <a href="/style.css">css</a>
            <a href="/files/no-extension" data-x="1">unknown</a>
        "##;
        let files = extract_files_from_html(&client, &base, html).await;
        let urls: Vec<&str> = files.iter().map(|f| f.url.as_str()).collect();
        assert!(urls.contains(&"https://example.test/files/app-1.2.exe"));
        assert!(urls.contains(&"https://example.test/files/app-1.2.tar.gz"));
        assert!(!urls.iter().any(|u| u.ends_with("/about") || u.ends_with(".css")));
    }
}
