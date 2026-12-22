// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// How much Lumen trusts the publisher behind a source.
///
/// This is deliberately separate from the file-risk label (`safe` / `caution` /
/// `danger`): trust describes *who* published the file, risk describes *what*
/// the file is and which warnings apply to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrustLevel {
    /// The author's own channel: author website, author GitHub, Winget,
    /// Flathub, Homebrew, or a Chocolatey package maintained by the author.
    /// Also GitHub release assets from a repository whose owner matches the
    /// name in the request ("google" → GoogleChrome, google, …).
    Official,
    /// A recognised distributor or mirror with editorial or moderation
    /// standards: SourceForge, Softpedia, Archive.org, popular mirrors.
    Verified,
    /// Torrents, forks of the product, unofficial repacks, forums, third-party
    /// file hosts, and unknown sources.
    Community,
}

impl TrustLevel {
    /// Lower rank means more trusted. Used to put Official sources first.
    pub fn rank(self) -> u8 {
        match self {
            Self::Official => 0,
            Self::Verified => 1,
            Self::Community => 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub id: String,
    pub title: String,
    pub url: String,
    pub source: String,
    pub category: String,
    pub size: Option<u64>,
    pub seeders: Option<u32>,
    pub risk: String,
    pub description: Option<String>,
    pub thumbnail: Option<String>,
    pub score: f64,
    pub trust: TrustLevel,
    /// True when the result is a descendant of the product the user asked for
    /// ("relectron" for "electron") rather than the product itself. Such
    /// results are grouped under the product and labelled as forks.
    pub fork: bool,
    /// Zero to five stars, used only for display. The `trust` level is the
    /// authoritative classification.
    pub rating: u8,
}

/// One downloadable option inside a file group.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceOption {
    pub id: String,
    pub title: String,
    pub url: String,
    pub source: String,
    pub trust: TrustLevel,
    pub rating: u8,
    pub size: Option<u64>,
    pub seeders: Option<u32>,
    pub risk: String,
    pub description: Option<String>,
    pub thumbnail: Option<String>,
    pub score: f64,
}

impl From<SearchResult> for SourceOption {
    fn from(result: SearchResult) -> Self {
        Self {
            id: result.id,
            title: result.title,
            url: result.url,
            source: result.source,
            trust: result.trust,
            rating: result.rating,
            size: result.size,
            seeders: result.seeders,
            risk: result.risk,
            description: result.description,
            thumbnail: result.thumbnail,
            score: result.score,
        }
    }
}

/// What a tile represents relative to the searched product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupKind {
    /// The product itself. Its sources are the download options.
    Product,
    /// Another product with a similar name; it has its own sources.
    Similar,
    /// An add-on of the product: extension, plugin, tool, companion build.
    Extensions,
    /// A descendant of the product: a fork or an unofficial derivative.
    Fork,
}

impl GroupKind {
    pub fn rank(self) -> u8 {
        match self {
            Self::Product => 0,
            Self::Similar => 1,
            Self::Extensions => 2,
            Self::Fork => 3,
        }
    }
}

/// A file-centric search result: one tile in the UI, with every known source
/// attached to it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileGroup {
    pub id: String,
    pub title: String,
    pub category: String,
    pub score: f64,
    /// The group's title is the thing the user searched for.
    pub exact: bool,
    /// Where this tile sits relative to the product.
    pub kind: GroupKind,
    /// For an add-on or a fork, the title of the product it belongs to.
    pub parent: Option<String>,
    /// True when at least one source is `Official`. The UI shows a warning when
    /// this is false.
    pub has_official: bool,
    /// Sorted best-first: Official, then Verified, then Community; within a
    /// trust level by rating and relevance.
    pub sources: Vec<SourceOption>,
    /// Provider statuses attached to the first FileGroup for UI display
    pub provider_status: Option<Vec<ProviderStatus>>,
}

/// Status of a search provider
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderStatus {
    pub name: String,
    pub status: ProviderStatusKind,
    pub result_count: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProviderStatusKind {
    Ok,
    Timeout,
    Error,
}

/// Resolved artifact after URL resolution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedArtifact {
    pub url: String,
    pub filename: String,
    pub content_type: Option<String>,
    pub size: Option<u64>,
    pub risk: String,
}

/// Download task with persistence fields
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    pub title: String,
    pub url: String,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub status: String,           // "queued" | "downloading" | "paused" | "completed" | "failed" | "cancelled"
    pub speed: f64,
    pub path: String,
    pub error: Option<String>,
    pub progress: f64,
    pub artifact: Option<ResolvedArtifact>, // resolved artifact info for provenance
    pub retry_count: u32,         // number of retry attempts
    /// Set when the file came from the driver centre, so the download can be
    /// installed without asking the user for a hardware id again (ADR-010).
    #[serde(default)]
    pub driver_hardware_id: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
}

/// Search history entry
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[allow(dead_code)]
pub struct SearchHistoryEntry {
    pub id: i64,
    pub query: String,
    pub category: Option<String>,
    pub result_count: i64,
    pub created_at: DateTime<Utc>,
}

/// Setting key-value pair
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[allow(dead_code)]
pub struct Setting {
    pub key: String,
    pub value: String,
}

/// Antivirus scan result
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AvResult {
    Clean,
    Threat,
    Unavailable,
    Error,
}

/// Antivirus engine used
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AvEngine {
    Defender,
    ClamAv,
    ClamAvSlow,
}

impl AvResult {
    pub fn as_str(&self) -> &'static str {
        match self {
            AvResult::Clean => "clean",
            AvResult::Threat => "threat",
            AvResult::Unavailable => "unavailable",
            AvResult::Error => "error",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "clean" => AvResult::Clean,
            "threat" => AvResult::Threat,
            "unavailable" => AvResult::Unavailable,
            _ => AvResult::Error,
        }
    }
}

impl AvEngine {
    pub fn as_str(&self) -> &'static str {
        match self {
            AvEngine::Defender => "defender",
            AvEngine::ClamAv => "clamav",
            AvEngine::ClamAvSlow => "clamavslow",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "defender" => AvEngine::Defender,
            "clamavslow" => AvEngine::ClamAvSlow,
            _ => AvEngine::ClamAv,
        }
    }
}

/// Antivirus cache entry
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AvCacheEntry {
    pub sha256: String,
    pub result: AvResult,
    pub threat_name: Option<String>,
    pub engine: AvEngine,
    pub scanned_at: i64,
    pub file_size: i64,
}

/// Torrent task (separate from HTTP downloads)
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TorrentTask {
    pub id: String,
    pub info_hash: String,
    pub magnet_url: String,
    pub name: String,
    pub total_size: u64,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub status: String, // 'queued' | 'downloading' | 'seeding' | 'paused' | 'completed' | 'failed' | 'cancelled'
    pub error: Option<String>,
    pub save_dir: String,
    pub files_json: String,           // JSON array of file info
    pub trackers_json: String,        // JSON array of tracker URLs
    pub selected_files_json: String,  // JSON array of selected file indices
    pub peers_connected: u32,
    pub peers_total: u32,
    pub download_speed: u64,
    pub upload_speed: u64,
    pub progress: f64,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub av_status: String,
    pub av_threat_name: Option<String>,
    pub av_scanned_at: Option<i64>,
}

/// Torrent file info for JSON storage
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TorrentFile {
    pub index: usize,
    pub path: String,
    pub length: u64,
    pub priority: u8,
    pub progress: f64,
}