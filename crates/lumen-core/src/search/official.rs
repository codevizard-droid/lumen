// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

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
use crate::security::assess_risk_provisional;
use async_trait::async_trait;
use reqwest::Client;

pub struct OfficialProvider;

struct Endpoint {
    url: &'static str,
    /// A short, human-readable name shown next to the source. The vendor URLs
    /// are often redirects, so the real file name is not known until download.
    label: &'static str,
}

struct Entry {
    aliases: &'static [&'static str],
    title: &'static str,
    category: &'static str,
    sources: &'static [Endpoint],
}

#[cfg(target_os = "windows")]
const CATALOG: &[Entry] = &[
    Entry {
        aliases: &["google", "chrome", "google chrome", "google chrome browser"],
        title: "Google Chrome",
        category: "app",
        sources: &[
            // The enterprise MSI is the complete offline installer. It is not
            // a bootstrapper and not a driver, so it is the browser itself.
            Endpoint {
                url: "https://dl.google.com/tag/s/dl/chrome/install/googlechromestandaloneenterprise64.msi",
                label: "64-bit MSI",
            },
            Endpoint {
                url: "https://dl.google.com/tag/s/dl/chrome/install/googlechromestandaloneenterprise.msi",
                label: "32-bit MSI",
            },
        ],
    },
    Entry {
        aliases: &["firefox", "mozilla firefox", "mozilla"],
        title: "Firefox",
        category: "app",
        sources: &[
            Endpoint {
                // Redirects to the current Firefox Setup .exe.
                url: "https://download.mozilla.org/?product=firefox-latest-ssl&os=win64&lang=en-US",
                label: "64-bit installer",
            },
            Endpoint {
                url: "https://download.mozilla.org/?product=firefox-latest-ssl&os=win&lang=en-US",
                label: "32-bit installer",
            },
        ],
    },
    Entry {
        aliases: &["telegram", "telegram desktop", "telegram messenger"],
        title: "Telegram Desktop",
        category: "app",
        sources: &[
            Endpoint {
                // Redirects to the current Telegram Desktop .exe.
                url: "https://telegram.org/dl/desktop/win64",
                label: "64-bit installer",
            },
            Endpoint {
                url: "https://telegram.org/dl/desktop/win64_portable",
                label: "64-bit portable",
            },
            Endpoint {
                // The 32-bit portable build also runs on 64-bit Windows.
                url: "https://telegram.org/dl/desktop/win_portable",
                label: "32-bit portable",
            },
        ],
    },
    Entry {
        aliases: &["7zip", "7-zip", "seven zip"],
        title: "7-Zip",
        category: "app",
        sources: &[
            Endpoint {
                url: "https://www.7-zip.org/a/7z2409-x64.exe",
                label: "64-bit installer",
            },
            Endpoint {
                url: "https://www.7-zip.org/a/7z2409.exe",
                label: "32-bit installer",
            },
        ],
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

        let slug = words(entry.title).join("-");
        Ok(entry
            .sources
            .iter()
            .enumerate()
            .map(|(index, endpoint)| SearchResult {
                id: format!("official-{slug}-{index}"),
                title: entry.title.into(),
                url: endpoint.url.into(),
                source: "Official".into(),
                category: entry.category.into(),
                size: None,
                seeders: None,
                risk: assess_risk_provisional(entry.title, endpoint.url, "Official"),
                description: Some(endpoint.label.into()),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Official,
                fork: false,
                rating: 5,
            })
            .collect())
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
    fn every_product_offers_more_than_one_official_source() {
        for entry in CATALOG {
            assert!(
                entry.sources.len() >= 2,
                "{} should have several official downloads",
                entry.title
            );
        }
    }

    #[test]
    fn a_brand_with_another_product_is_not_matched() {
        assert!(find_entry("google earth").is_none());
        assert!(find_entry("google drive").is_none());
        assert!(find_entry("chrome remote desktop").is_none());
    }
}
