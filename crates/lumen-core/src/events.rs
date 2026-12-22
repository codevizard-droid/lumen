// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Transport-agnostic event sink.
//!
//! The core never knows how events reach the interface. The Tauri adapter maps
//! these calls to the existing `*-progress`/`driver-install-*` events so the
//! React frontend keeps working; the Slint adapter (Stage 2+) will bind them to
//! view-model properties instead. [`NoopEvents`] is used by tests.

use crate::models::{DownloadTask, TorrentTask};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DriverStatusEvent {
    pub hardware_id: String,
    pub stage: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DriverLogEvent {
    pub hardware_id: String,
    pub line: String,
}

/// Receives progress and status updates from background core tasks.
///
/// Every method has a default no-op implementation so an adapter only
/// overrides the events it cares about and tests can use [`NoopEvents`].
pub trait EventSink: Send + Sync + 'static {
    fn download_progress(&self, _task: &DownloadTask) {}
    fn download_removed(&self, _id: &str) {}
    fn torrent_progress(&self, _task: &TorrentTask) {}
    fn driver_status(&self, _event: &DriverStatusEvent) {}
    fn driver_log(&self, _event: &DriverLogEvent) {}
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoopEvents;

impl EventSink for NoopEvents {}
