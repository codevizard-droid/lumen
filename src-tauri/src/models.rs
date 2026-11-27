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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    pub title: String,
    pub url: String,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub status: String,
    pub speed: f64,
    pub path: String,
    pub error: Option<String>,
    pub progress: f64,
}
