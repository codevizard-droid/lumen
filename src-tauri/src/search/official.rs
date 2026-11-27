//! Official download endpoints for well-known products.
//!
//! GitHub is an excellent source for developer tools, but it is not a product
//! catalogue: searching "chrome" there returns extensions, drivers and helper
//! libraries, not the browser. For a small set of popular consumer products we
//! therefore keep the vendor's own download endpoint, which is the most
//! trustworthy source there is (`TrustLevel::Official`).
//!
//! An entry is used only when the cleaned query equals one of its aliases, so
//! `google` and `google chrome` resolve to Chrome while `google earth` does
//! not. The list is intentionally short; new products can be added without
//! touching the grouping or UI code.

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use crate::security::assess_risk;
use async_trait::async_trait;
use reqwest::Client;

pub struct OfficialProvider;

struct Entry {
    aliases: &'static [&'static str],
    title: &'static str,
    url: &'static str,
    category: &'static str,
}

#[cfg(target_os = "windows")]
const CATALOG: &[Entry] = &[
    Entry {
        aliases: &["google", "chrome", "google chrome", "google chrome browser"],
        title: "Google Chrome",
        // The enterprise MSI is the complete offline installer. It is not a
        // bootstrapper and not a driver, so it is the browser itself.
        url: "https://dl.google.com/tag/s/dl/chrome/install/googlechromestandaloneenterprise64.msi",
        category: "app",
    },
    Entry {
        aliases: &["firefox", "mozilla firefox", "mozilla"],
        title: "Firefox",
        // Redirects to the current Firefox Setup .exe.
        url: "https://download.mozilla.org/?product=firefox-latest-ssl&os=win64&lang=en-US",
        category: "app",
    },
    Entry {
        aliases: &["telegram", "telegram desktop", "telegram messenger"],
        title: "Telegram Desktop",
        // Redirects to the current Telegram Desktop .exe.
        url: "https://telegram.org/dl/desktop/win64",
        category: "app",
    },
    Entry {
        aliases: &["7zip", "7-zip", "seven zip"],
        title: "7-Zip",
        url: "https://www.7-zip.org/a/7z2409-x64.exe",
        category: "app",
    },
];

#[cfg(not(target_os = "windows"))]
const CATALOG: &[Entry] = &[];

fn words(value: &str) -> Vec<String> {
    let mut normalized = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch.is_alphanumeric() {
            normalized.extend(ch.to_lowercase());
        } else {
            normalized.push(' ');
        }
    }
    normalized.split_whitespace().map(str::to_string).collect()
}

fn is_filler(word: &str) -> bool {
    matches!(
        word,
        "download"
            | "free"
            | "latest"
            | "new"
            | "app"
            | "application"
            | "official"
            | "installer"
            | "setup"
            | "for"
            | "the"
            | "windows"
            | "win"
            | "pc"
            | "x64"
            | "x86"
            | "32"
            | "64"
            | "bit"
            | "browser"
    )
}

fn cleaned(value: &str) -> Vec<String> {
    words(value)
        .into_iter()
        .filter(|word| !is_filler(word))
        .collect()
}

fn find_entry(query: &str) -> Option<&'static Entry> {
    let query = cleaned(query);
    if query.is_empty() {
        return None;
    }

    CATALOG
        .iter()
        .filter(|entry| entry.aliases.iter().any(|alias| cleaned(alias) == query))
        .max_by_key(|entry| {
            entry
                .aliases
                .iter()
                .map(|alias| cleaned(alias).len())
                .max()
                .unwrap_or(0)
        })
}

#[async_trait]
impl SearchProvider for OfficialProvider {
    fn name(&self) -> &str {
        "Official"
    }

    async fn search(&self, query: &str, _client: &Client) -> Result<Vec<SearchResult>, String> {
        let Some(entry) = find_entry(query) else {
            return Ok(Vec::new());
        };

        Ok(vec![SearchResult {
            id: format!("official-{}", words(entry.title).join("-")),
            title: entry.title.into(),
            url: entry.url.into(),
            source: "Official".into(),
            category: entry.category.into(),
            size: None,
            seeders: None,
            risk: assess_risk(entry.title, entry.url, "Official"),
            description: None,
            thumbnail: None,
            score: 0.0,
            trust: TrustLevel::Official,
            fork: false,
            rating: 5,
        }])
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn brands_resolve_to_the_product() {
        assert_eq!(find_entry("google").map(|e| e.title), Some("Google Chrome"));
        assert_eq!(
            find_entry("google chrome download").map(|e| e.title),
            Some("Google Chrome")
        );
        assert_eq!(find_entry("chrome").map(|e| e.title), Some("Google Chrome"));
        assert_eq!(find_entry("firefox").map(|e| e.title), Some("Firefox"));
    }

    #[test]
    fn a_brand_with_another_product_is_not_matched() {
        assert!(find_entry("google earth").is_none());
        assert!(find_entry("google drive").is_none());
        assert!(find_entry("chrome remote desktop").is_none());
    }
}
