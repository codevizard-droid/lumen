// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Lumen backend core — everything behind the interface, independent of any
//! GUI toolkit (ADR-015, Stage 1).
//!
//! The core owns search providers, the resolver, the HTTP download engine,
//! BitTorrent, SQLite persistence, the driver centre, antivirus scanning,
//! software inventory/updates and the backend side of self-update metadata.
//! Interface adapters (Tauri today, Slint from Stage 2) call [`Core`] and
//! receive updates through [`events::EventSink`].

pub mod antivirus;
pub mod db;
pub mod device;
pub mod downloader;
pub mod events;
pub mod gallerydl;
pub mod icons;
pub mod installer;
pub mod inventory;
pub mod models;
pub mod page;
pub mod ranking;
pub mod recipes;
pub mod resolver;
pub mod search;
pub mod security;
pub mod settings;
pub mod torrent;
pub mod updates;
pub mod updater;
pub mod ytdlp;

use crate::db::Database;
use crate::downloader::DownloadManager;
use crate::events::{EventSink, NoopEvents};
use crate::models::{FileGroup, ProviderStatus, ResolvedArtifact};
use crate::search::driver::{self, DriverDetail};
use crate::torrent::TorrentManager;
use std::path::Path;
use std::sync::Arc;

/// All long-lived backend services. An adapter creates one `Core` per process
/// and keeps the returned `Arc`.
pub struct Core {
    pub db: Database,
    pub downloads: DownloadManager,
    pub torrents: Arc<TorrentManager>,
    pub events: Arc<dyn EventSink>,
}

impl Core {
    /// Open the database in `data_dir`, start the torrent manager and prepare
    /// the download queue. No downloads are started until [`Core::restore`].
    pub async fn open(
        data_dir: impl AsRef<Path>,
        events: Arc<dyn EventSink>,
    ) -> Result<Arc<Self>, String> {
        let db = Database::open(data_dir.as_ref())
            .await
            .map_err(|error| format!("Database error: {error}"))?;
        let downloads = DownloadManager::with_backend(Some(db.clone()), events.clone());
        let torrents = TorrentManager::new(db.clone(), events.clone()).await?;
        Ok(Arc::new(Self {
            db,
            downloads,
            torrents,
            events,
        }))
    }

    /// Same as [`Core::open`] without any event sink (headless/tests).
    pub async fn open_without_events(data_dir: impl AsRef<Path>) -> Result<Arc<Self>, String> {
        Self::open(data_dir, Arc::new(NoopEvents)).await
    }

    /// Restore persisted active downloads and torrents after a restart.
    /// Mirrors the startup logic that used to live in the Tauri setup hook.
    pub async fn restore(&self) {
        if let Ok(active_tasks) = self.db.get_active_download_tasks().await {
            for task in active_tasks {
                downloader::restore_task(&self.downloads, task).await;
            }
        }
        if let Ok(active_torrents) = self.db.get_active_torrent_tasks().await {
            for task in active_torrents {
                if matches!(
                    task.status.as_str(),
                    "downloading" | "seeding" | "paused"
                ) {
                    let _ = self.torrents.start_torrent(task.magnet_url, task.save_dir).await;
                }
            }
        }
    }
}

/// Search command shared by all interfaces: the driver centre answers
/// `category == "driver"` queries with package results, everything else goes
/// through the search engine.
pub async fn search(
    query: String,
    category: Option<String>,
) -> Result<Vec<FileGroup>, String> {
    if category.as_deref() == Some("driver") {
        let client = driver::client();
        let details = driver::search(&client, &query).await?;
        return Ok(driver::to_file_groups(details));
    }

    let engine = search::SearchEngine::new();
    Ok(engine.search(&query, category.as_deref()).await)
}

pub async fn search_with_status(
    query: String,
    category: Option<String>,
) -> Result<(Vec<FileGroup>, Vec<ProviderStatus>), String> {
    let engine = search::SearchEngine::new();
    Ok(engine.search_with_status(&query, category.as_deref()).await)
}

pub async fn search_drivers(hardware_id: String) -> Result<Vec<DriverDetail>, String> {
    let client = driver::client();
    driver::search(&client, &hardware_id).await
}

pub async fn resolve_download(url: String, source: String) -> Result<ResolvedArtifact, String> {
    resolver::resolve(&url, &source).await
}
