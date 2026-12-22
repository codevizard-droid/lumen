// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Turn provider results into the tiles the user sees.
//!
//! The model is deliberately small:
//!
//! - **Product** — the file the query names. `google` → the Google tile, whose
//!   sources are the official installers. It is always the first tile.
//! - **Similar** — a different product whose name is close to the query
//!   (`google earth`). It has its own sources and its own download button.
//! - **Extensions** — add-ons of the product (`google chrome extensions`,
//!   `electron/electron-forge`). Shown after the product.
//! - **Fork** — a derivative of the product (`relectron` for `electron`).
//!   Shown last.
//!
//! Every source is a link that actually downloads a file: a repository or
//! listing page is rewritten to its latest release, and anything that cannot
//! be resolved to a file is dropped instead of being offered to the user.

use crate::models::{FileGroup, GroupKind, SearchResult, TrustLevel};
use crate::resolver::{is_container_page, is_direct_file};
use crate::security::assess_risk_provisional;
use std::collections::{HashMap, HashSet};

/// One tile never turns into an endless list.
const MAX_SOURCES_PER_GROUP: usize = 24;

/// Related tiles are capped so the main product stays visible without
/// scrolling.
const MAX_PRODUCT: usize = 1;
const MAX_SIMILAR: usize = 3;
const MAX_EXTENSIONS: usize = 3;
const MAX_FORKS: usize = 2;

#[derive(Debug, Clone)]
struct Classified {
    kind: GroupKind,
    title: String,
    /// Normalised title used to merge equal tiles.
    key: String,
    parent: Option<String>,
}

fn product(title: &str) -> Classified {
    Classified {
        kind: GroupKind::Product,
        title: title.to_string(),
        key: "product".into(),
        parent: None,
    }
}

fn similar(title: &str) -> Classified {
    let key = key_of(title);
    Classified {
        kind: GroupKind::Similar,
        title: title.to_string(),
        key,
        parent: None,
    }
}

fn extensions(title: &str, parent: &str) -> Classified {
    let key = key_of(title);
    Classified {
        kind: GroupKind::Extensions,
        title: title.to_string(),
        key,
        parent: Some(parent.to_string()),
    }
}

fn fork(title: &str, parent: &str) -> Classified {
    let key = key_of(title);
    Classified {
        kind: GroupKind::Fork,
        title: title.to_string(),
        key,
        parent: Some(parent.to_string()),
    }
}

fn is_extension_word(word: &str) -> bool {
    matches!(
        word,
        "extension"
            | "plugin"
            | "addon"
            | "toolbar"
            | "theme"
            | "widget"
            | "wrapper"
            | "helper"
            | "skin"
            | "userscript"
            | "mod"
    )
}

/// Words that name a companion tool or an official sub-project, not a
/// different product: `electron-forge`, `electron-builder`, `electron/cli`.
fn is_tool_word(word: &str) -> bool {
    matches!(
        word,
        "forge"
            | "builder"
            | "packager"
            | "cli"
            | "sdk"
            | "api"
            | "devtools"
            | "tool"
            | "tools"
            | "toolkit"
            | "runtime"
            | "fuses"
            | "installer"
            | "build"
            | "template"
            | "boilerplate"
            | "starter"
            | "fiddle"
            | "repro"
            | "demo"
            | "demos"
            | "vue"
            | "react"
            | "angular"
            | "svelte"
            | "nuxt"
            | "example"
            | "sample"
            | "samples"
            | "quickstart"
            | "start"
            | "docs"
            | "doc"
            | "website"
            | "site"
            | "homepage"
            | "blog"
            | "driver"
            | "headless"
            | "shell"
            | "node"
            | "cdp"
            | "mcp"
            | "skill"
            | "decryptor"
            | "win32"
            | "linux"
            | "mac"
            | "arm64"
            | "x64"
    )
}

/// Nouns that describe what the product is, not which product it is.
fn is_container_word(word: &str) -> bool {
    matches!(
        word,
        "chrome"
            | "chromium"
            | "browser"
            | "editor"
            | "app"
            | "desktop"
            | "suite"
            | "client"
            | "search"
            | "engine"
            | "player"
            | "reader"
            | "viewer"
            | "terminal"
            | "shell"
    )
}

/// Words a download page appends to the product name.
fn is_generic_word(word: &str) -> bool {
    matches!(
        word,
        "the"
            | "a"
            | "an"
            | "for"
            | "and"
            | "with"
            | "free"
            | "download"
            | "latest"
            | "new"
            | "official"
            | "full"
            | "online"
            | "get"
            | "install"
            | "windows"
            | "linux"
            | "mac"
            | "macos"
            | "android"
            | "ios"
            | "pc"
            | "win"
    )
}

fn is_noise_word(word: &str) -> bool {
    if is_generic_word(word) {
        return true;
    }
    // Version numbers and years (`chrome 141`, `ubuntu 24 04`) do not name the
    // product, so they must not split a title into a different tile.
    if !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    if matches!(
        word,
        "setup"
            | "installer"
            | "portable"
            | "x64"
            | "x86"
            | "win32"
            | "win64"
            | "amd64"
            | "arm64"
            // Release tags on media files describe the encode, not the work.
            | "1080p"
            | "720p"
            | "480p"
            | "2160p"
            | "4k"
            | "8k"
            | "uhd"
            | "hdr"
            | "bluray"
            | "brrip"
            | "bdrip"
            | "webrip"
            | "webdl"
            | "hdtv"
            | "dvdrip"
            | "x264"
            | "x265"
            | "h264"
            | "h265"
            | "hevc"
            | "aac"
            | "ac3"
            | "dts"
            | "remux"
    ) {
        return true;
    }
    let without_v = word.strip_prefix('v').unwrap_or(word);
    (word.starts_with('v')
        && !without_v.is_empty()
        && without_v.chars().all(|c| c.is_ascii_digit()))
        || (without_v.contains('.') && without_v.chars().all(|c| c.is_ascii_digit() || c == '.'))
}

/// Words that identify a title: lowercase, punctuation removed, versions and
/// download-page filler dropped, plurals folded. Years are kept.
fn tokens(value: &str) -> Vec<String> {
    let mut normalized = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch.is_alphanumeric() || ch == '+' {
            normalized.extend(ch.to_lowercase());
        } else {
            normalized.push(' ');
        }
    }
    normalized
        .split_whitespace()
        .filter(|word| !is_noise_word(word))
        .map(singular)
        .collect()
}

fn singular(word: &str) -> String {
    let mut word = word.to_string();
    if word.len() > 3
        && word.ends_with('s')
        && !word.ends_with("ss")
        && !word.ends_with("us")
        && !word.ends_with("is")
        && !word.ends_with("os")
        && !is_extension_word(&word)
    {
        word.pop();
    }
    word
}

fn key_of(value: &str) -> String {
    tokens(value).join(" ")
}

fn starts_with(words: &[String], prefix: &[String]) -> bool {
    !prefix.is_empty() && words.len() >= prefix.len() && words[..prefix.len()] == prefix[..]
}

fn extension_of_name(name: &str) -> Option<&'static str> {
    const EXTENSIONS: &[&str] = &[
        ".tar.gz",
        ".tar.xz",
        ".tar.bz2",
        ".tgz",
        ".appimage",
        ".zip",
        ".7z",
        ".rar",
        ".exe",
        ".msi",
        ".deb",
        ".rpm",
        ".dmg",
        ".pkg",
        ".apk",
        ".jar",
        ".bin",
        ".iso",
        ".mp4",
        ".mkv",
        ".mp3",
        ".flac",
        ".pdf",
        ".epub",
    ];
    let lower = name.to_lowercase();
    EXTENSIONS
        .iter()
        .copied()
        .find(|extension| lower.ends_with(extension))
}

fn strip_known_extension(value: &str) -> String {
    match extension_of_name(value) {
        Some(extension) => value[..value.len() - extension.len()].to_string(),
        None => value.to_string(),
    }
}

fn collapse(value: &str) -> String {
    value
        .replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A human title for a source: `owner/repo` → `repo`, no archive extension.
fn display_title(title: &str, source: &str) -> String {
    let mut value = title.trim().to_string();
    if source == "GitHub" {
        if let Some((_, repo)) = value.rsplit_once('/') {
            value = repo.to_string();
        }
    }
    collapse(&strip_known_extension(&value))
}

fn split_repo(title: &str) -> Option<(String, String)> {
    let cleaned = title
        .trim()
        .trim_end_matches('/')
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    if let Some(rest) = cleaned.strip_prefix("github.com/") {
        let mut parts = rest.split('/');
        let owner = parts.next()?;
        let repo = parts.next()?;
        if owner.is_empty() || repo.is_empty() {
            return None;
        }
        return Some((owner.to_string(), repo.to_string()));
    }
    let (owner, repo) = cleaned.split_once('/')?;
    if owner.is_empty() || repo.is_empty() || owner.contains(' ') || repo.contains(' ') {
        return None;
    }
    Some((owner.to_string(), repo.to_string()))
}

/// `GoogleChrome` belongs to `google`; `GoogleChrome` also belongs to `chrome`.
fn brand_owner(brand: &str, owner: &str) -> bool {
    let brand = brand.to_lowercase();
    let owner = owner.to_lowercase();
    if brand.is_empty() || owner.is_empty() || brand == owner {
        return false;
    }
    if owner.chars().count() > brand.chars().count() + 8 {
        return false;
    }

    let extra = if let Some(rest) = owner.strip_prefix(&brand) {
        rest
    } else if let Some(rest) = owner.strip_suffix(&brand) {
        rest
    } else {
        return false;
    };

    // The rest must be a word of its own: `GoogleChrome` (google + chrome),
    // not `chromedp` (chrome + dp) and not `chrome-php`.
    extra.chars().count() >= 3 && extra.chars().all(|c| c.is_alphanumeric()) && !is_tool_word(extra)
}

fn shares_word(words: &[String], product_words: &[String]) -> bool {
    words
        .iter()
        .any(|word| product_words.iter().any(|product| word == product))
}

fn classify_github(
    owner: &str,
    repo: &str,
    explicit_fork: bool,
    product_title: &str,
    product_words: &[String],
) -> Option<Classified> {
    let repo_words = tokens(&strip_known_extension(repo));
    let repo_title = display_title(repo, "GitHub");
    let repo_key = repo_words.join(" ");
    let product_key = product_words.join(" ");

    // Curated "awesome-x" lists are not products or add-ons.
    if repo_words
        .iter()
        .any(|word| word == "awesome" || word == "list" || word == "lists")
    {
        return None;
    }

    if repo_key == product_key {
        return Some(if explicit_fork {
            fork(&repo_title, product_title)
        } else {
            product(product_title)
        });
    }

    // The repository name starts with the product: `electron-forge`,
    // `google-chrome-extensions`.
    if starts_with(&repo_words, product_words) && repo_words.len() > product_words.len() {
        let suffix = &repo_words[product_words.len()..];
        if suffix
            .iter()
            .any(|word| is_extension_word(word) || is_tool_word(word))
        {
            return Some(extensions(&repo_title, product_title));
        }
        if suffix.iter().any(|word| {
            matches!(
                word.as_str(),
                "fork" | "unofficial" | "backup" | "clone" | "mirror"
            )
        }) {
            return Some(fork(&repo_title, product_title));
        }
        if suffix.iter().all(|word| is_container_word(word)) {
            return Some(product(product_title));
        }
        return Some(similar(&repo_title));
    }

    // The owner is the product or its brand: `electron/forge`,
    // `GoogleChrome/chrome` for "google".
    let owner_is_product = owner.eq_ignore_ascii_case(product_title);
    let owner_is_brand = brand_owner(product_title, owner);
    if owner_is_product || owner_is_brand {
        if repo_words.len() == 1 && is_container_word(&repo_words[0]) {
            return Some(product(product_title));
        }
        if repo_words
            .iter()
            .any(|word| is_extension_word(word) || is_tool_word(word))
        {
            return Some(extensions(&repo_title, product_title));
        }
        return Some(similar(&repo_title));
    }

    // A single token that ends with the product: `relectron` for `electron`.
    if product_words.len() == 1
        && repo_words.len() == 1
        && repo_words[0].len() > product_words[0].len()
        && repo_words[0].ends_with(&product_words[0])
    {
        return Some(fork(&repo_title, product_title));
    }

    if explicit_fork {
        return Some(fork(&repo_title, product_title));
    }

    // A repository whose name pairs the product with a tool word
    // (`angular-electron`) is an add-on, not a competing product.
    if repo_words
        .iter()
        .any(|word| is_extension_word(word) || is_tool_word(word))
    {
        return Some(extensions(&repo_title, product_title));
    }

    // A GitHub hit that only mentions the query in its description is a
    // different app, not a similar product. Drop it instead of padding the
    // tile list with noise.
    shares_word(&repo_words, product_words).then(|| similar(&repo_title))
}

fn classify_words(
    title: &str,
    words: &[String],
    explicit_fork: bool,
    product_title: &str,
    product_words: &[String],
) -> Option<Classified> {
    let title = display_title(title, "");
    if words == product_words {
        return Some(product(product_title));
    }

    if starts_with(words, product_words) && words.len() > product_words.len() {
        let suffix = &words[product_words.len()..];
        if suffix
            .iter()
            .any(|word| is_extension_word(word) || is_tool_word(word))
        {
            return Some(extensions(&title, product_title));
        }
        if suffix.iter().any(|word| {
            matches!(
                word.as_str(),
                "fork" | "unofficial" | "repack" | "backup" | "clone" | "mirror"
            )
        }) {
            return Some(fork(&title, product_title));
        }
        if suffix
            .iter()
            .all(|word| is_container_word(word) || is_generic_word(word))
        {
            return Some(product(product_title));
        }
        if explicit_fork {
            return Some(fork(&title, product_title));
        }
        // `Ubuntu Server`, `Google Earth`: a short extension of the name is a
        // related product. A long torrent-style title is not.
        if suffix.len() <= 2 {
            return Some(similar(&title));
        }
        return None;
    }

    if product_words.len() == 1
        && words.len() == 1
        && words[0].len() > product_words[0].len()
        && words[0].ends_with(&product_words[0])
    {
        return Some(fork(&title, product_title));
    }

    if explicit_fork {
        return Some(fork(&title, product_title));
    }

    // Archive and torrent titles that merely contain the query are almost
    // always unrelated files. Similar products come from structured sources
    // (GitHub owners, short prefixed names) instead.
    None
}

fn classify(
    result: &SearchResult,
    product_title: &str,
    product_words: &[String],
) -> Option<Classified> {
    if result.source == "Official" {
        // The vendor catalogue knows the product's real name, which is better
        // than echoing the query ("google" → "Google Chrome").
        return Some(product(&result.title));
    }

    if result.source == "Web" {
        // A web result is a direct file found for the query. Its page title is
        // not the product name, so it is always a source of the product.
        return Some(product(product_title));
    }

    if result.source == "GitHub" {
        if let Some((owner, repo)) = split_repo(&result.title) {
            return classify_github(&owner, &repo, result.fork, product_title, product_words);
        }
    }

    let title = display_title(&result.title, &result.source);
    let words = tokens(&title);
    classify_words(&title, &words, result.fork, product_title, product_words)
}

/// A link the app can actually download. Repository and listing pages become
/// their latest release; Archive.org pages are resolved by `resolver`; a page
/// that is neither is dropped.
fn downloadable_url(url: &str, source: &str) -> Option<String> {
    match source {
        "GitHub" => {
            if is_container_page(url) {
                github_release_url(url)
            } else {
                Some(url.to_string())
            }
        }
        "Archive.org" | "Torrent" => Some(url.to_string()),
        // Vendor endpoints are allowed to redirect to the installer, so their
        // URL does not have to end in an archive extension.
        "Official" => Some(url.to_string()),
        _ => is_direct_file(url).then(|| url.to_string()),
    }
}

fn github_release_url(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    if parsed.host_str()? != "github.com" {
        return None;
    }
    let segments: Vec<&str> = parsed
        .path_segments()?
        .filter(|segment| !segment.is_empty())
        .collect();
    if segments.len() < 2 {
        return None;
    }
    Some(format!(
        "https://github.com/{}/{}/releases/latest",
        segments[0], segments[1]
    ))
}

/// A tile next to the product must describe the same kind of thing. Searching
/// for an app should not surface a lecture about electrons just because the
/// word appears in its title.
fn same_kind(product: &str, candidate: &str) -> bool {
    const MEDIA: &[&str] = &["video", "audio", "image"];
    if product == candidate {
        return true;
    }
    if MEDIA.contains(&product) {
        return MEDIA.contains(&candidate);
    }
    if product == "app" || product == "document" {
        return candidate == product;
    }
    true
}

/// Collapse the provider output into tiles.
pub(crate) fn group_results(results: Vec<SearchResult>, query: &str) -> Vec<FileGroup> {
    let product_title = collapse(query);
    let product_words = tokens(&product_title);

    let mut groups: Vec<FileGroup> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();

    // A vendor catalogue entry is the authoritative product. GitHub repos
    // named after the product are usually libraries or tools about it
    // (`chrome-php/chrome`), not the product itself, so they must not be
    // listed as official downloads of the vendor's tile.
    let has_vendor_product = results.iter().any(|result| result.source == "Official");

    for result in results {
        let Some(classified) = classify(&result, &product_title, &product_words) else {
            continue;
        };
        if has_vendor_product && result.source == "GitHub" && classified.kind == GroupKind::Product
        {
            continue;
        }
        let group_key = format!("{}|{}", classified.kind.rank(), classified.key);
        let position = *index.entry(group_key).or_insert_with(|| {
            groups.push(FileGroup {
                id: format!("group-{}", uuid::Uuid::new_v4()),
                title: classified.title.clone(),
                category: result.category.clone(),
                score: result.score,
                exact: classified.kind == GroupKind::Product,
                kind: classified.kind,
                parent: classified.parent.clone(),
                has_official: false,
                sources: Vec::new(),
                provider_status: None,
            });
            groups.len() - 1
        });

        let group = &mut groups[position];
        if result.score > group.score {
            group.score = result.score;
        }
        if !group
            .sources
            .iter()
            .any(|source| source.source == result.source && source.url == result.url)
        {
            group.sources.push(result.into());
        }
    }

    // No result looked like the product (common for documents and media).
    // Promote the best match so the first tile still answers the query.
    if !groups.iter().any(|group| group.kind == GroupKind::Product) {
        if let Some(best) = groups.iter_mut().max_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        }) {
            best.kind = GroupKind::Product;
            best.title = product_title.clone();
            best.parent = None;
            best.exact = true;
        }
    }

    let product_category = groups
        .iter()
        .find(|group| group.kind == GroupKind::Product)
        .map(|group| group.category.clone())
        .unwrap_or_default();
    groups.retain(|group| {
        group.kind == GroupKind::Product || same_kind(&product_category, &group.category)
    });

    for group in &mut groups {
        let mut seen = HashSet::new();
        group.sources.retain_mut(|source| {
            let Some(url) = downloadable_url(&source.url, &source.source) else {
                return false;
            };
            let key = format!("{}|{}", source.source, url);
            if !seen.insert(key) {
                return false;
            }
            source.url = url;
            source.risk = assess_risk_provisional(&source.title, &source.url, &source.source);
            true
        });

        group.sources.sort_by(|a, b| {
            a.trust
                .rank()
                .cmp(&b.trust.rank())
                // The vendor's own endpoint comes before a GitHub release of
                // the same trust level.
                .then_with(|| (a.source != "Official").cmp(&(b.source != "Official")))
                .then_with(|| b.rating.cmp(&a.rating))
                .then_with(|| {
                    b.score
                        .partial_cmp(&a.score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });
        group.sources.truncate(MAX_SOURCES_PER_GROUP);
        group.has_official = group
            .sources
            .iter()
            .any(|source| source.trust == TrustLevel::Official);
    }

    groups.retain(|group| !group.sources.is_empty());
    groups.sort_by(|a, b| {
        a.kind.rank().cmp(&b.kind.rank()).then_with(|| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });

    let mut counts: HashMap<GroupKind, usize> = HashMap::new();
    groups.retain(|group| {
        let limit = match group.kind {
            GroupKind::Product => MAX_PRODUCT,
            GroupKind::Similar => MAX_SIMILAR,
            GroupKind::Extensions => MAX_EXTENSIONS,
            GroupKind::Fork => MAX_FORKS,
        };
        let count = counts.entry(group.kind).or_insert(0);
        *count += 1;
        *count <= limit
    });

    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(
        id: &str,
        title: &str,
        source: &str,
        trust: TrustLevel,
        rating: u8,
        score: f64,
    ) -> SearchResult {
        SearchResult {
            id: id.into(),
            title: title.into(),
            url: match source {
                "GitHub" => format!("https://github.com/{title}"),
                "Archive.org" => format!("https://archive.org/details/{id}"),
                _ => format!("https://example.com/{id}.zip"),
            },
            source: source.into(),
            category: "app".into(),
            size: None,
            seeders: None,
            risk: "safe".into(),
            description: None,
            thumbnail: None,
            score,
            trust,
            fork: false,
            rating,
        }
    }

    fn github(id: &str, title: &str, score: f64) -> SearchResult {
        result(id, title, "GitHub", TrustLevel::Official, 5, score)
    }

    #[test]
    fn google_folds_the_browser_into_the_product() {
        let groups = group_results(
            vec![
                github("gh-chrome", "GoogleChrome/chrome", 96.0),
                github("gh-google", "google/google", 90.0),
                github("gh-gemini", "google/gemini", 85.0),
            ],
            "google",
        );

        let product = &groups[0];
        assert_eq!(product.title, "google");
        assert_eq!(product.kind, GroupKind::Product);
        assert_eq!(product.sources.len(), 2, "Chrome and Google are sources");
        assert!(
            groups
                .iter()
                .any(|group| group.title == "gemini" && group.kind == GroupKind::Similar)
        );
    }

    #[test]
    fn product_is_followed_by_addons_then_forks() {
        let groups = group_results(
            vec![
                github("gh-electron", "electron/electron", 97.0),
                github("gh-forge", "electron/forge", 91.0),
                github("gh-relectron", "girlie/relectron", 85.0),
            ],
            "electron",
        );

        let kinds: Vec<GroupKind> = groups.iter().map(|group| group.kind).collect();
        assert_eq!(kinds[0], GroupKind::Product);
        assert!(kinds.contains(&GroupKind::Extensions));
        assert!(kinds.contains(&GroupKind::Fork));
        let extensions = kinds
            .iter()
            .position(|kind| *kind == GroupKind::Extensions)
            .unwrap();
        let forks = kinds
            .iter()
            .position(|kind| *kind == GroupKind::Fork)
            .unwrap();
        assert!(extensions < forks, "{kinds:?}");
    }

    #[test]
    fn different_brand_product_is_similar_not_a_source() {
        let groups = group_results(
            vec![
                github("gh-google", "google/google", 90.0),
                github("gh-earth", "google/earth", 80.0),
            ],
            "google",
        );

        let product = &groups[0];
        assert_eq!(product.sources.len(), 1);
        let earth = groups
            .iter()
            .find(|group| group.title == "earth")
            .expect("Google Earth is its own tile");
        assert_eq!(earth.kind, GroupKind::Similar);
        assert_eq!(earth.sources.len(), 1);
    }

    #[test]
    fn a_vendor_product_does_not_absorb_github_lookalikes() {
        let groups = group_results(
            vec![
                result(
                    "official-chrome",
                    "Google Chrome",
                    "Official",
                    TrustLevel::Official,
                    5,
                    100.0,
                ),
                github("gh-chrome-php", "chrome-php/chrome", 80.0),
            ],
            "chrome",
        );

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].title, "Google Chrome");
        assert_eq!(groups[0].sources.len(), 1);
        assert_eq!(groups[0].sources[0].source, "Official");
    }

    #[test]
    fn web_results_are_product_sources_not_separate_products() {
        let groups = group_results(
            vec![result(
                "web-1",
                "vscode-setup.exe",
                "Web",
                TrustLevel::Community,
                2,
                70.0,
            )],
            "google",
        );

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].title, "google");
        assert_eq!(groups[0].kind, GroupKind::Product);
    }

    #[test]
    fn sources_are_ranked_by_trust() {
        let groups = group_results(
            vec![
                result(
                    "torrent-1",
                    "Google Chrome 141",
                    "Torrent",
                    TrustLevel::Community,
                    2,
                    90.0,
                ),
                result(
                    "archive-1",
                    "Google Chrome",
                    "Archive.org",
                    TrustLevel::Verified,
                    3,
                    80.0,
                ),
                github("gh-1", "GoogleChrome/chrome", 70.0),
            ],
            "google",
        );

        let trusts: Vec<TrustLevel> = groups[0].sources.iter().map(|s| s.trust).collect();
        assert_eq!(
            trusts,
            vec![
                TrustLevel::Official,
                TrustLevel::Verified,
                TrustLevel::Community
            ]
        );
    }

    #[test]
    fn media_resolution_is_not_a_different_product() {
        let mut movie = result(
            "archive-1",
            "Big Buck Bunny 1080p",
            "Archive.org",
            TrustLevel::Verified,
            3,
            80.0,
        );
        movie.category = "video".into();

        let groups = group_results(vec![movie], "big buck bunny");
        assert_eq!(groups[0].title, "big buck bunny");
        assert_eq!(groups[0].kind, GroupKind::Product);
    }

    #[test]
    fn media_about_an_app_is_not_a_similar_product() {
        let mut lecture = result(
            "archive-1",
            "Electron microscopy 1968",
            "Archive.org",
            TrustLevel::Verified,
            3,
            80.0,
        );
        lecture.category = "document".into();

        let groups = group_results(
            vec![github("gh-1", "electron/electron", 97.0), lecture],
            "electron",
        );
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].kind, GroupKind::Product);
    }

    #[test]
    fn unrelated_github_app_is_dropped() {
        let groups = group_results(
            vec![github("gh-vscode", "microsoft/vscode", 80.0)],
            "electron",
        );
        assert!(
            groups.is_empty(),
            "VS Code is not a similar Electron product"
        );
    }

    #[test]
    fn official_catalog_names_the_product() {
        let mut chrome = result(
            "official-1",
            "Google Chrome",
            "Official",
            TrustLevel::Official,
            5,
            100.0,
        );
        chrome.url = "https://dl.google.com/chrome.msi".into();

        let groups = group_results(vec![chrome], "google");
        assert_eq!(groups[0].title, "Google Chrome");
        assert_eq!(groups[0].kind, GroupKind::Product);
        assert_eq!(groups[0].sources.len(), 1);
    }

    #[test]
    fn repository_pages_become_release_links() {
        let groups = group_results(vec![github("gh-1", "electron/electron", 97.0)], "electron");
        let source = &groups[0].sources[0];
        assert_eq!(
            source.url,
            "https://github.com/electron/electron/releases/latest"
        );
    }

    #[test]
    fn pages_that_are_not_files_are_dropped() {
        let mut page = result(
            "web-page",
            "Download page",
            "Web",
            TrustLevel::Community,
            2,
            80.0,
        );
        page.url = "https://example.com/download".into();

        let groups = group_results(vec![page], "tool");
        assert!(groups.is_empty());
    }

    #[test]
    fn best_match_becomes_the_product_when_nothing_matches_exactly() {
        let groups = group_results(
            vec![result(
                "archive-1",
                "Ubuntu 24.04 Desktop",
                "Archive.org",
                TrustLevel::Verified,
                3,
                70.0,
            )],
            "ubuntu",
        );

        assert_eq!(groups[0].kind, GroupKind::Product);
        assert_eq!(groups[0].title, "ubuntu");
        assert!(groups[0].exact);
    }

    #[test]
    fn extensions_have_the_product_as_parent() {
        let groups = group_results(
            vec![
                github("gh-1", "electron/electron", 97.0),
                github("gh-2", "electron/forge", 91.0),
            ],
            "electron",
        );
        let addon = groups
            .iter()
            .find(|group| group.kind == GroupKind::Extensions)
            .unwrap();
        assert_eq!(addon.parent.as_deref(), Some("electron"));
    }
}
