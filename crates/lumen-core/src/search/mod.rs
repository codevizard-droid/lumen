// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::models::{FileGroup, ProviderStatus, ProviderStatusKind, SearchResult};
use crate::ranking::score_result;
use async_trait::async_trait;
use reqwest::Client;
use std::time::Duration;
use tokio::time::timeout;

pub mod appimage;
pub mod archive;
pub mod aur;
pub mod category;
pub mod codeberg;
pub mod cratesio;
pub mod driver;
pub mod filehippo;
pub mod fosshub;
pub mod flathub;
pub mod github;
pub mod gitlab;
pub mod homebrew;
pub mod microsoft_store;
mod group;
pub mod npm;
pub mod official;
pub mod package_manager;
pub mod pypi;
pub mod recipes;
pub mod snapcraft;
pub mod softpedia;
pub mod sourceforge;
pub mod torrent;
pub mod web;
pub mod winget;

use group::group_results;

#[async_trait]
pub trait SearchProvider: Send + Sync {
    fn name(&self) -> &str;
    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String>;
}

pub struct SearchEngine {
    providers: Vec<Box<dyn SearchProvider>>,
    per_provider_timeout: Duration,
}

impl SearchEngine {
    pub fn new() -> Self {
        Self {
            providers: vec![
                // The vendor endpoint comes first so its display name ("Google
                // Chrome") becomes the product tile's title when it matches.
                Box::new(official::OfficialProvider),
                Box::new(github::GithubProvider),
                Box::new(archive::ArchiveProvider),
                Box::new(package_manager::PackageManagerProvider),
                // Additional package managers and repositories
                Box::new(snapcraft::SnapcraftProvider),
                Box::new(microsoft_store::MicrosoftStoreProvider),
                Box::new(pypi::PyPIProvider),
                Box::new(npm::NpmProvider),
                Box::new(cratesio::CratesIoProvider),
                // Additional download sites
                Box::new(fosshub::FossHubProvider),
                Box::new(sourceforge::SourceForgeProvider),
                Box::new(filehippo::FileHippoProvider),
                Box::new(softpedia::SoftpediaProvider),
                Box::new(winget::WingetProvider),
                Box::new(flathub::FlathubProvider),
                Box::new(gitlab::GitLabProvider),
                Box::new(codeberg::CodebergProvider),
                Box::new(aur::AurProvider),
                Box::new(homebrew::HomebrewCaskProvider),
                Box::new(appimage::AppImageHubProvider),
                Box::new(recipes::RecipesProvider),
                Box::new(torrent::TorrentProvider),
                // Web is kept as a source of direct file links only. Page
                // results are discarded, so the user never leaves Lumen for a
                // browser.
                Box::new(web::WebProvider),
            ],
            per_provider_timeout: Duration::from_secs(8),
        }
    }

    #[allow(dead_code)]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.per_provider_timeout = timeout;
        self
    }

    pub async fn search(&self, query: &str, _category: Option<&str>) -> Vec<FileGroup> {
        let (groups, _statuses) = self.search_with_status(query, _category).await;
        groups
    }

    pub async fn search_with_status(&self, query: &str, _category: Option<&str>) -> (Vec<FileGroup>, Vec<ProviderStatus>) {
        let client = Client::builder()
            .user_agent(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
            )
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| Client::new());

        let mut tasks = Vec::new();
        for provider in &self.providers {
            let q = query.to_string();
            let c = client.clone();
            let provider_name = provider.name().to_string();
            let timeout_dur = self.per_provider_timeout;
            
            tasks.push(async move {
                let result = timeout(timeout_dur, provider.search(&q, &c)).await;
                match result {
                    Ok(Ok(results)) => (provider_name, ProviderStatusKind::Ok, results, None),
                    Ok(Err(e)) => (provider_name, ProviderStatusKind::Error, vec![], Some(e)),
                    Err(_) => (provider_name, ProviderStatusKind::Timeout, vec![], Some("Timeout".into())),
                }
            });
        }

        let results = futures_util::future::join_all(tasks).await;
        
        let mut all: Vec<SearchResult> = Vec::new();
        let mut provider_statuses = Vec::new();

        for (name, status, mut provider_results, error) in results {
            let count = provider_results.len();
            provider_statuses.push(ProviderStatus {
                name: name.clone(),
                status: status.clone(),
                result_count: count,
                error,
            });
            
            for r in &mut provider_results {
                score_result(r, query);
            }
            all.extend(provider_results);
        }

        // Deduplicate by canonical URL (simple version)
        all.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        
        // Simple deduplication: keep first occurrence of each URL
        let mut seen = std::collections::HashSet::new();
        all.retain(|r| seen.insert(r.url.clone()));
        
        all.truncate(150);
        
        let groups = group_results(all, query);

        // Attach provider statuses to the first group for UI display
        let mut final_groups = groups;
        if !final_groups.is_empty() {
            final_groups[0].provider_status = Some(provider_statuses.clone());
        }

        (final_groups, provider_statuses)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security::assess_risk_provisional;

    /// Live smoke test against the real providers. Ignored by default so CI and
    /// offline builds stay deterministic; run with:
    ///   cargo test --lib -- --ignored
    #[tokio::test]
    #[ignore = "hits the network"]
    async fn live_search_returns_ranked_results() {
        let engine = SearchEngine::new();
        let (results, _statuses) = engine.search_with_status("ubuntu", None).await;
        assert!(!results.is_empty(), "expected at least one result");
        assert!(
            results.windows(2).all(|w| w[0].score >= w[1].score),
            "results must be sorted by descending score"
        );
        assert!(
            results.iter().any(|r| r.sources.iter().any(|s| s.trust == crate::models::TrustLevel::Official)),
            "at least one official source should answer"
        );
    }

    #[test]
    fn test_risk_matrix() {
        // Attributed + NonExecutable = safe
        assert_eq!(assess_risk_provisional("repo", "https://github.com/user/repo", "GitHub"), "safe");
        // Attributed + Executable = caution
        assert_eq!(assess_risk_provisional("app.exe", "https://github.com/user/app.exe", "GitHub"), "caution");
        // Unattributed + NonExecutable = caution
        assert_eq!(assess_risk_provisional("doc.pdf", "https://example.com/doc.pdf", "Web"), "caution");
        // Unattributed + Executable = danger
        assert_eq!(assess_risk_provisional("malware.exe", "https://example.com/malware.exe", "Web"), "danger");
        assert_eq!(assess_risk_provisional("torrent.exe", "magnet:?xt=urn:btih:...&dn=torrent.exe", "Torrent"), "danger");
    }
}