// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! HTTP download engine.
//!
//! The engine keeps one invariant: a file that has the final name is complete.
//! Bytes are written to `<name>.part`, and only a finished transfer is renamed
//! to `<name>`. A cancelled transfer therefore never leaves a truncated file
//! that looks finished, and a paused transfer keeps its `.part` so it can be
//! resumed.
//!
//! Control is a single atomic per task ([`RUN`] / [`PAUSE`] / [`CANCEL`])
//! rather than a shared "cancel" boolean, because pause and cancel used to be
//! the same signal: cancelling removed the file, and a pause that raced with it
//! could still overwrite the status.
//!
//! Task state is persisted in SQLite (ADR-003 is superseded by ADR-009): a task
//! list survives a restart, and active tasks are restored from the database.

use crate::antivirus::AntivirusScanner;
use crate::db::Database;
use crate::events::{EventSink, NoopEvents};
use crate::models::{DownloadTask, ResolvedArtifact};
use futures_util::StreamExt;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use tokio::io::AsyncWriteExt;
use tokio::sync::{Mutex, Semaphore};

/// The transfer should continue.
pub const RUN: u8 = 0;
/// The transfer should stop and keep its `.part` file.
pub const PAUSE: u8 = 1;
/// The transfer should stop and delete its `.part` file.
pub const CANCEL: u8 = 2;

#[derive(Clone)]
pub struct DownloadManager {
    pub tasks: Arc<Mutex<HashMap<String, DownloadTask>>>,
    pub controls: Arc<Mutex<HashMap<String, Arc<AtomicU8>>>>,
    /// The running transfer of each task. Resume awaits the previous transfer
    /// before starting a new one, so two loops never append to the same `.part`.
    pub handles: Arc<Mutex<HashMap<String, tokio::task::JoinHandle<()>>>>,
    pub queue: Arc<Mutex<VecDeque<String>>>, // task IDs in order
    pub semaphore: Arc<Mutex<Arc<Semaphore>>>, // dynamically changeable concurrency limit
    db: Option<Database>,
    events: Arc<dyn EventSink>,
}

impl DownloadManager {
    /// Headless manager without persistence or event delivery (tests).
    pub fn new() -> Self {
        Self::with_backend(None, Arc::new(NoopEvents))
    }

    /// Manager wired to SQLite persistence and an adapter's event sink.
    pub fn with_backend(db: Option<Database>, events: Arc<dyn EventSink>) -> Self {
        Self {
            tasks: Arc::new(Mutex::new(HashMap::new())),
            controls: Arc::new(Mutex::new(HashMap::new())),
            handles: Arc::new(Mutex::new(HashMap::new())),
            queue: Arc::new(Mutex::new(VecDeque::new())),
            semaphore: Arc::new(Mutex::new(Arc::new(Semaphore::new(3)))), // default 3 concurrent
            db,
            events,
        }
    }

    pub fn db(&self) -> Option<&Database> {
        self.db.as_ref()
    }

    pub fn events(&self) -> &Arc<dyn EventSink> {
        &self.events
    }

    pub async fn set_concurrency(&self, limit: usize) {
        let mut sem = self.semaphore.lock().await;
        *sem = Arc::new(Semaphore::new(limit));
    }

    pub async fn get_semaphore(&self) -> Arc<Semaphore> {
        self.semaphore.lock().await.clone()
    }
}

/// Cross-platform default download folder.
///
/// Uses the OS "Downloads" directory (on Windows this is `%USERPROFILE%\Downloads`,
/// on Linux `$XDG_DOWNLOAD_DIR` / `~/Downloads`) with a `Lumen` subfolder, so no
/// machine-specific paths are ever hardcoded.
pub fn default_download_dir_path() -> PathBuf {
    let base = dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Lumen")
}

/// The partial file next to the final one: `setup.exe` → `setup.exe.part`.
pub fn part_path(final_path: &Path) -> PathBuf {
    let mut name = final_path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    name.push(".part");
    final_path.with_file_name(name)
}

/// A path that does not exist yet and whose `.part` sibling is also free:
/// `name (1).ext`, `name (2).ext`, …
///
/// Without this, downloading a second file with the same name would append to
/// (or overwrite) the first one. The `.part` check matters after a restart: a
/// killed download can leave an orphaned `.part` that a new transfer would
/// otherwise resume into.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let free = |candidate: &Path| !candidate.exists() && !part_path(candidate).exists();

    let candidate = dir.join(name);
    if free(&candidate) {
        return candidate;
    }

    let path = Path::new(name);
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let stem = name.strip_suffix(&extension).unwrap_or(name).to_string();

    for index in 1..1000 {
        let candidate = dir.join(format!("{stem} ({index}){extension}"));
        if free(&candidate) {
            return candidate;
        }
    }
    dir.join(name)
}

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
        )
        .timeout(std::time::Duration::from_secs(3600))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Emit a task update. Progress writes are ignored once the task left the
/// `downloading` state, so a late chunk cannot resurrect a paused task.
async fn report(
    manager: &DownloadManager,
    id: &str,
    only_while_downloading: bool,
) {
    let tasks = manager.tasks.lock().await;
    if let Some(task) = tasks.get(id) {
        if only_while_downloading && task.status != "downloading" {
            return;
        }
        manager.events.download_progress(task);
    }
}

/// Replace the task's status (and optional error/path), emit it, and persist it.
async fn set_status(
    manager: &DownloadManager,
    id: &str,
    status: &str,
    error: Option<String>,
    path: Option<PathBuf>,
) {
    let snapshot = {
        let mut tasks = manager.tasks.lock().await;
        let Some(task) = tasks.get_mut(id) else {
            return;
        };
        task.status = status.to_string();
        task.error = error;
        task.speed = 0.0;
        if let Some(path) = path {
            task.path = path.to_string_lossy().to_string();
        }
        if status == "completed" {
            task.progress = 100.0;
            if task.total_bytes > 0 {
                task.downloaded_bytes = task.total_bytes;
            }
        }
        task.clone()
    };

    manager.events.download_progress(&snapshot);

    if let Some(db) = manager.db() {
        match status {
            "completed" => {
                let _ = db
                    .update_task_progress(
                        id,
                        snapshot.downloaded_bytes,
                        snapshot.total_bytes,
                        0.0,
                        "completed",
                        snapshot.progress,
                    )
                    .await;
                let _ = db.mark_task_completed(id).await;
            }
            "failed" => {
                let message = snapshot.error.as_deref().unwrap_or("Failed");
                let _ = db.mark_task_failed(id, message).await;
            }
            "cancelled" => {
                let _ = db.mark_task_cancelled(id).await;
            }
            _ => {
                let _ = db
                    .update_task_progress(
                        id,
                        snapshot.downloaded_bytes,
                        snapshot.total_bytes,
                        snapshot.speed,
                        status,
                        snapshot.progress,
                    )
                    .await;
            }
        }
    }
}

/// Update byte counters while the task is downloading.
async fn progress(
    manager: &DownloadManager,
    id: &str,
    downloaded: u64,
    total: u64,
    speed: f64,
) {
    let snapshot = {
        let mut tasks = manager.tasks.lock().await;
        let Some(task) = tasks.get_mut(id) else {
            return;
        };
        if task.status != "downloading" {
            return;
        }
        task.downloaded_bytes = downloaded;
        if total > 0 {
            task.total_bytes = total;
        }
        task.speed = speed;
        task.progress = if task.total_bytes > 0 {
            ((downloaded as f64 / task.total_bytes as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        task.clone()
    };

    manager.events.download_progress(&snapshot);
    if let Some(db) = manager.db() {
        let _ = db
            .update_task_progress(
                id,
                snapshot.downloaded_bytes,
                snapshot.total_bytes,
                snapshot.speed,
                "downloading",
                snapshot.progress,
            )
            .await;
    }
}

/// Read the control flag of a task.
async fn control_of(manager: &DownloadManager, id: &str) -> Option<Arc<AtomicU8>> {
    manager.controls.lock().await.get(id).cloned()
}

fn segment_path(part: &Path, index: usize) -> PathBuf {
    let mut name = part
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    name.push(format!(".seg{index}"));
    part.with_file_name(name)
}

async fn remove_segments(part: &Path, connections: usize) {
    for index in 0..connections.max(1) {
        let _ = tokio::fs::remove_file(segment_path(part, index)).await;
    }
}

/// One ranged transfer into its own temporary segment file.
async fn download_segment(
    client: &reqwest::Client,
    url: &str,
    start: u64,
    end: u64,
    path: &Path,
    control: &Arc<AtomicU8>,
    abort: &std::sync::atomic::AtomicBool,
    progress_tx: &tokio::sync::mpsc::UnboundedSender<u64>,
) -> Result<(), String> {
    let response = client
        .get(url)
        .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err("range-unsupported".into());
    }

    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|error| error.to_string())?;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if abort.load(Ordering::Relaxed) {
            return Err("aborted".into());
        }
        match control.load(Ordering::Relaxed) {
            CANCEL => return Err("cancelled".into()),
            PAUSE => return Err("paused".into()),
            _ => {}
        }
        let bytes = chunk.map_err(|error| error.to_string())?;
        file.write_all(&bytes)
            .await
            .map_err(|error| error.to_string())?;
        let _ = progress_tx.send(bytes.len() as u64);
    }
    file.flush().await.map_err(|error| error.to_string())?;
    let _ = file.sync_all().await;
    Ok(())
}

/// Multi-connection download of a fresh file that supports `Range`.
///
/// Returns `Err("fallback")` if the server turns out not to support ranged
/// requests after the probe, so the caller can retry with the normal
/// single-stream path. On pause/cancel the first segment's contiguous prefix
/// is kept as `<name>.part`, preserving single-stream resume.
async fn download_file_segmented(
    manager: &DownloadManager,
    id: &str,
    url: &str,
    final_path: &Path,
    control: &Arc<AtomicU8>,
    total: u64,
    client: &reqwest::Client,
) -> Result<(), String> {
    let part = part_path(final_path);
    if let Some(parent) = part.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }
    let _ = tokio::fs::remove_file(&part).await;

    let requested = std::env::var("LUMEN_DOWNLOAD_CONNECTIONS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(4)
        .clamp(2, 8);
    let connections = requested.min((total / (512 * 1024)).max(2) as usize);
    let chunk = total / connections as u64;

    let (progress_tx, mut progress_rx) = tokio::sync::mpsc::unbounded_channel::<u64>();
    let monitor_manager = manager.clone();
    let monitor_id = id.to_string();
    let monitor = tokio::spawn(async move {
        let mut downloaded = 0u64;
        let mut speed = 0.0f64;
        let mut last = std::time::Instant::now();
        let mut last_bytes = 0u64;
        while let Some(delta) = progress_rx.recv().await {
            downloaded += delta;
            let elapsed = last.elapsed().as_secs_f64();
            if elapsed >= 0.25 {
                speed = (downloaded - last_bytes) as f64 / elapsed;
                progress(&monitor_manager, &monitor_id, downloaded, total, speed).await;
                last = std::time::Instant::now();
                last_bytes = downloaded;
            }
        }
        progress(&monitor_manager, &monitor_id, downloaded, total, speed).await;
    });

    let abort = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut handles = Vec::new();
    for index in 0..connections {
        let start = index as u64 * chunk;
        let end = if index + 1 == connections {
            total - 1
        } else {
            (index + 1) as u64 * chunk - 1
        };
        if start > end {
            continue;
        }
        let seg_path = segment_path(&part, index);
        let client = client.clone();
        let url = url.to_string();
        let control = control.clone();
        let abort = abort.clone();
        let tx = progress_tx.clone();
        handles.push(tokio::spawn(async move {
            download_segment(&client, &url, start, end, &seg_path, &control, &abort, &tx).await
        }));
    }
    drop(progress_tx);

    let mut first_error: Option<String> = None;
    for handle in handles {
        match handle.await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                abort.store(true, Ordering::Relaxed);
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
            Err(error) => {
                abort.store(true, Ordering::Relaxed);
                if first_error.is_none() {
                    first_error = Some(error.to_string());
                }
            }
        }
    }
    let _ = monitor.await;

    if let Some(error) = first_error {
        // Keep the contiguous prefix that segment 0 wrote; the regular HTTP
        // resume path can continue from it. Other segments are discarded.
        let seg0 = segment_path(&part, 0);
        let _ = tokio::fs::remove_file(&part).await;
        if seg0.exists() {
            let _ = tokio::fs::rename(&seg0, &part).await;
        }
        remove_segments(&part, connections).await;
        if error == "paused" || error == "cancelled" {
            if error == "cancelled" {
                let _ = tokio::fs::remove_file(&part).await;
            }
            set_status(manager, id, &error, None, None).await;
        }
        return Err(error);
    }

    // Concatenate the segment files in order into the final `.part`.
    let mut output = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&part)
        .await
        .map_err(|error| error.to_string())?;
    for index in 0..connections {
        let seg = segment_path(&part, index);
        let mut input = tokio::fs::File::open(&seg)
            .await
            .map_err(|error| format!("Missing segment {index}: {error}"))?;
        tokio::io::copy(&mut input, &mut output)
            .await
            .map_err(|error| error.to_string())?;
        let _ = tokio::fs::remove_file(&seg).await;
    }
    output
        .flush()
        .await
        .map_err(|error| error.to_string())?;
    let _ = output.sync_all().await;
    drop(output);

    finish(manager, id, &part, final_path.to_path_buf()).await
}

/// Transfer one URL to `<final_path>.part`, then atomically finalize it.
///
/// Returns `Err("paused")` or `Err("cancelled")` when the control flag asked
/// the transfer to stop; other errors are transient and retried by
/// [`download_with_retry`].
async fn download_file(
    manager: &DownloadManager,
    id: &str,
    url: &str,
    final_path: &Path,
    control: &Arc<AtomicU8>,
) -> Result<(), String> {
    let part = part_path(final_path);
    match control.load(Ordering::Relaxed) {
        CANCEL => {
            let _ = tokio::fs::remove_file(&part).await;
            set_status(manager, id, "cancelled", None, None).await;
            return Err("cancelled".into());
        }
        PAUSE => {
            set_status(manager, id, "paused", None, None).await;
            return Err("paused".into());
        }
        _ => {}
    }

    let client = http_client();
    let mut existing = tokio::fs::metadata(&part)
        .await
        .map(|metadata| metadata.len())
        .unwrap_or(0);

    let mut request = client.get(url);
    if existing > 0 {
        request = request.header("Range", format!("bytes={existing}-"));
    }

    let mut response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
            if crate::ytdlp::supports_url(url) && crate::ytdlp::is_available() {
                return download_with_ytdlp(manager, id, url, final_path, control).await;
            }
            return Err(error.to_string());
        }
    };

    // A media page (YouTube, Vimeo, …) answers with HTML, not a file. Hand
    // that URL to yt-dlp when it is installed instead of saving the page.
    let is_html = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_ascii_lowercase().starts_with("text/html"))
        .unwrap_or(false);
    if crate::ytdlp::supports_url(url)
        && crate::ytdlp::is_available()
        && (is_html || !response.status().is_success())
    {
        drop(response);
        return download_with_ytdlp(manager, id, url, final_path, control).await;
    }

    // The whole file is already on disk.
    if response.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        drop(response);
        match control.load(Ordering::Relaxed) {
            CANCEL => {
                let _ = tokio::fs::remove_file(&part).await;
                set_status(manager, id, "cancelled", None, None).await;
                return Err("cancelled".into());
            }
            PAUSE => {
                set_status(manager, id, "paused", None, None).await;
                return Err("paused".into());
            }
            _ => {}
        }
        finish(manager, id, &part, final_path.to_path_buf()).await?;
        return Ok(());
    }

    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }

    // Fresh large files on range-capable servers are fetched with several
    // parallel connections. If the server rejects a ranged request, the
    // segment files are discarded and the normal single-stream path runs.
    if existing == 0 {
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        let accepts_ranges = response
            .headers()
            .get(reqwest::header::ACCEPT_RANGES)
            .and_then(|value| value.to_str().ok())
            .map(|value| value.to_ascii_lowercase().contains("bytes"))
            .unwrap_or(false);
        let total = response.content_length().unwrap_or(0);
        if accepts_ranges && total >= 4 * 1024 * 1024 && !content_type.starts_with("text/html") {
            drop(response);
            match download_file_segmented(
                manager, id, url, final_path, control, total, &client,
            )
            .await
            {
                Ok(()) => return Ok(()),
                Err(error)
                    if error == "range-unsupported"
                        && control.load(Ordering::Relaxed) == RUN =>
                {
                    // The server ignored `Range`: clean up and continue with
                    // the normal single-stream transfer.
                    let part = part_path(final_path);
                    let _ = tokio::fs::remove_file(&part).await;
                    remove_segments(&part, 8).await;
                    existing = 0;
                    response = client
                        .get(url)
                        .send()
                        .await
                        .map_err(|error| error.to_string())?;
                    if !response.status().is_success() {
                        return Err(format!("HTTP {}", response.status()));
                    }
                }
                Err(error) => return Err(error),
            }
        }
    }

    // A server may ignore `Range` and send the whole body with 200. Appending
    // it to an existing `.part` would corrupt the file, so start over.
    let resumed = response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    if existing > 0 && !resumed {
        existing = 0;
    }

    let total = response
        .content_length()
        .map(|length| length + existing)
        .unwrap_or(existing);

    if let Some(parent) = part.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }

    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .open(&part)
        .await
        .map_err(|error| error.to_string())?;

    let mut stream = response.bytes_stream();
    let mut downloaded = existing;
    let mut last_update = std::time::Instant::now();
    let mut last_bytes = downloaded;

    loop {
        match control.load(Ordering::Relaxed) {
            CANCEL => {
                drop(file);
                let _ = tokio::fs::remove_file(&part).await;
                set_status(manager, id, "cancelled", None, None).await;
                return Err("cancelled".into());
            }
            PAUSE => {
                let _ = file.flush().await;
                drop(file);
                // The command already set "paused"; keep the `.part` for resume.
                set_status(manager, id, "paused", None, None).await;
                return Err("paused".into());
            }
            _ => {}
        }

        let Some(chunk) = stream.next().await else {
            break;
        };
        match chunk {
            Ok(bytes) => {
                if let Err(error) = file.write_all(&bytes).await {
                    return Err(error.to_string());
                }
                downloaded += bytes.len() as u64;

                if last_update.elapsed().as_millis() > 250 {
                    let elapsed = last_update.elapsed().as_secs_f64();
                    let speed = if elapsed > 0.0 {
                        (downloaded - last_bytes) as f64 / elapsed
                    } else {
                        0.0
                    };
                    progress(manager, id, downloaded, total, speed).await;
                    last_update = std::time::Instant::now();
                    last_bytes = downloaded;
                }
            }
            Err(error) => return Err(error.to_string()),
        }
    }

    if let Err(error) = file.flush().await {
        return Err(error.to_string());
    }
    let _ = file.sync_all().await;
    drop(file);

    match control.load(Ordering::Relaxed) {
        CANCEL => {
            let _ = tokio::fs::remove_file(&part).await;
            set_status(manager, id, "cancelled", None, None).await;
            return Err("cancelled".into());
        }
        PAUSE => {
            set_status(manager, id, "paused", None, None).await;
            return Err("paused".into());
        }
        _ => {}
    }

    finish(manager, id, &part, final_path.to_path_buf()).await
}

/// Download a media page through `yt-dlp`, then finalize it like an HTTP
/// transfer so the task list, persistence and AV scan behave identically.
async fn download_with_ytdlp(
    manager: &DownloadManager,
    id: &str,
    url: &str,
    final_path: &Path,
    control: &Arc<AtomicU8>,
) -> Result<(), String> {
    let dest_dir = final_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let _ = tokio::fs::create_dir_all(&dest_dir).await;

    let progress_manager = manager.clone();
    let progress_id = id.to_string();
    let on_progress = move |downloaded: u64, total: u64, speed: f64| {
        let manager = progress_manager.clone();
        let id = progress_id.clone();
        tokio::spawn(async move {
            progress(&manager, &id, downloaded, total, speed).await;
        });
    };

    match crate::ytdlp::fetch(url, &dest_dir, control, on_progress).await {
        Ok(fetched) => {
            // Prefer the name requested by the resolver when the extension
            // matches (the server may have chosen `.webm` instead of `.mp4`).
            let target = if fetched.extension() == final_path.extension() {
                if final_path.exists() {
                    unique_path(
                        final_path.parent().unwrap_or(&dest_dir),
                        &final_path
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_default(),
                    )
                } else {
                    final_path.to_path_buf()
                }
            } else {
                fetched.clone()
            };
            if target != fetched {
                tokio::fs::rename(&fetched, &target)
                    .await
                    .map_err(|error| format!("Failed to finalize file: {error}"))?;
            }
            complete(manager, id, target).await;
            Ok(())
        }
        Err(error) if error == "paused" || error == "cancelled" => {
            set_status(manager, id, &error, None, None).await;
            Err(error)
        }
        Err(error) => Err(error),
    }
}

/// Move the completed `.part` to its final name (collision-safe) and mark the
/// task completed.
async fn finish(
    manager: &DownloadManager,
    id: &str,
    part: &Path,
    final_path: PathBuf,
) -> Result<(), String> {
    // The path was reserved at start, but another program may have created it
    // while the download ran.
    let target = if final_path.exists() {
        unique_path(
            final_path.parent().unwrap_or_else(|| Path::new(".")),
            &final_path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default(),
        )
    } else {
        final_path
    };

    if let Err(error) = tokio::fs::rename(part, &target).await {
        return Err(format!("Failed to finalize file: {error}"));
    }

    complete(manager, id, target).await;
    Ok(())
}

/// Mark a task completed at `target` and kick off the background AV scan.
async fn complete(manager: &DownloadManager, id: &str, target: PathBuf) {
    set_status(manager, id, "completed", None, Some(target.clone())).await;

    // Trigger AV scan in background.
    if let Some(db) = manager.db() {
        let scanner = AntivirusScanner::new(db.clone());
        tokio::spawn(async move {
            let result = scanner.scan_file(&target).await;
            tracing::debug!("AV scan result for {}: {:?}", target.display(), result.result);
        });
    }
}

/// Run one transfer with the retry/backoff policy of the queue.
async fn download_with_retry(
    manager: DownloadManager,
    id: String,
    url: String,
    final_path: PathBuf,
    control: Arc<AtomicU8>,
) {
    // Acquire semaphore for this download.
    let semaphore = manager.get_semaphore().await;
    let Ok(_permit) = semaphore.acquire_owned().await else {
        return;
    };

    let max_retries = 3;
    let mut retry_count: u32 = 0;

    loop {
        if control.load(Ordering::Relaxed) != RUN {
            break;
        }

        {
            let mut tasks = manager.tasks.lock().await;
            if let Some(task) = tasks.get_mut(&id) {
                task.retry_count = retry_count;
            }
        }

        let result =
            download_file(&manager, &id, &url, &final_path, &control).await;

        match result {
            Ok(()) => break,
            Err(e) if e == "paused" || e == "cancelled" => break,
            Err(e) => {
                if control.load(Ordering::Relaxed) != RUN {
                    break;
                }
                retry_count += 1;
                if retry_count > max_retries {
                    set_status(
                        &manager,
                        &id,
                        "failed",
                        Some(format!("Failed after {max_retries} retries: {e}")),
                        None,
                    )
                    .await;
                    break;
                }

                {
                    let mut tasks = manager.tasks.lock().await;
                    if let Some(task) = tasks.get_mut(&id) {
                        task.retry_count = retry_count;
                        task.error = None;
                    }
                }

                // Exponential backoff: 500ms, 1s, 2s.
                let delay_ms = 500u64.saturating_mul(1u64 << (retry_count - 1).min(10));
                tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
            }
        }
    }

    // Semaphore released here when _permit drops.
    // Process next in queue.
    process_queue(manager);
}

fn process_queue(manager: DownloadManager) {
    let mgr = manager.clone();

    tokio::spawn(async move {
        process_queue_inner(mgr).await;
    });
}

async fn process_queue_inner(manager: DownloadManager) {
    loop {
        let next_id = {
            let mut queue = manager.queue.lock().await;
            queue.pop_front()
        };

        let Some(id) = next_id else {
            return; // Queue empty
        };

        let prepared = {
            let mut tasks = manager.tasks.lock().await;
            if let Some(task) = tasks.get_mut(&id) {
                if task.status != "queued" {
                    continue;
                }
                task.status = "downloading".into();
                task.error = None;
                let control = manager.controls.lock().await.get(&id).cloned();
                Some((
                    task.url.clone(),
                    PathBuf::from(&task.path),
                    control,
                    task.downloaded_bytes,
                    task.total_bytes,
                    task.progress,
                ))
            } else {
                continue; // Task not found, process next
            }
        };

        let Some((url, final_path, control, downloaded, total, progress_value)) = prepared else {
            continue;
        };
        let Some(control) = control else {
            continue;
        };
        if control.load(Ordering::Relaxed) != RUN {
            continue;
        }

        if let Some(db) = manager.db() {
            let _ = db
                .update_task_progress(
                    &id,
                    downloaded,
                    total,
                    0.0,
                    "downloading",
                    progress_value,
                )
                .await;
        }
        report(&manager, &id, false).await;

        let worker = manager.clone();
        let id_clone = id.clone();
        let url_clone = url.clone();
        let path_clone = final_path.clone();
        let control_clone = control.clone();

        let handle = tokio::spawn(async move {
            download_with_retry(
                worker,
                id_clone,
                url_clone,
                path_clone,
                control_clone,
            )
            .await;
        });
        manager.handles.lock().await.insert(id.clone(), handle);
    }
}

/// Shared implementation for Tauri commands and the backend driver installer.
async fn create_download(
    manager: &DownloadManager,
    url: String,
    title: String,
    save_dir: Option<String>,
    artifact: Option<ResolvedArtifact>,
    driver_hardware_id: Option<String>,
) -> Result<DownloadTask, String> {
    if url.starts_with("magnet:") {
        return Err(
            "Magnet links are not supported by the built-in HTTP downloader yet. Use the copy button."
                .into(),
        );
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(format!("'{url}' is not an HTTP(S) URL."));
    }

    let dir = save_dir
        .map(PathBuf::from)
        .unwrap_or_else(default_download_dir_path);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|error| error.to_string())?;

    let fallback = url
        .rsplit('/')
        .next()
        .unwrap_or("download.bin")
        .split('?')
        .next()
        .unwrap_or("download.bin")
        .to_string();
    let raw_name = if title.trim().is_empty() {
        fallback
    } else {
        title
    };
    let safe_name = sanitize_filename::sanitize(&raw_name);
    let safe_name = if safe_name.trim().is_empty() {
        "download.bin".to_string()
    } else {
        safe_name
    };
    let final_path = unique_path(&dir, &safe_name);

    let id = uuid::Uuid::new_v4().to_string();
    let artifact = artifact.unwrap_or_else(|| ResolvedArtifact {
        url: url.clone(),
        filename: final_path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| safe_name.clone()),
        content_type: None,
        size: None,
        risk: "caution".to_string(),
    });

    let task = DownloadTask {
        id: id.clone(),
        title: raw_name.clone(),
        url: url.clone(),
        total_bytes: artifact.size.unwrap_or(0),
        downloaded_bytes: 0,
        status: "queued".into(),
        speed: 0.0,
        path: final_path.to_string_lossy().to_string(),
        error: None,
        progress: 0.0,
        artifact: Some(artifact),
        retry_count: 0,
        driver_hardware_id,
        created_at: Some(chrono::Utc::now()),
        completed_at: None,
    };

    manager.tasks.lock().await.insert(id.clone(), task.clone());
    manager
        .controls
        .lock()
        .await
        .insert(id.clone(), Arc::new(AtomicU8::new(RUN)));
    manager.queue.lock().await.push_back(id.clone());

    // Save to database.
    if let Some(db) = manager.db() {
        let _ = db.save_download_task(&task).await;
    }

    process_queue(manager.clone());

    Ok(task)
}

/// Start a download from the driver installer, where the artifact context is
/// known to the backend (ADR-010).
pub async fn start_download_inner(
    manager: &DownloadManager,
    url: String,
    title: String,
    save_dir: Option<String>,
    driver_hardware_id: Option<String>,
) -> Result<DownloadTask, String> {
    create_download(
        manager,
        url,
        title,
        save_dir,
        None,
        driver_hardware_id,
    )
    .await
}

/// Restore an active task loaded from SQLite on startup.
pub async fn restore_task(manager: &DownloadManager, task: DownloadTask) {
    let id = task.id.clone();
    if manager.tasks.lock().await.contains_key(&id) {
        return;
    }

    let paused = task.status == "paused";
    let mut restored = task;
    if !paused {
        restored.status = "queued".into();
    }
    restored.speed = 0.0;
    restored.error = None;

    manager.tasks.lock().await.insert(id.clone(), restored.clone());
    manager.controls.lock().await.insert(
        id.clone(),
        Arc::new(AtomicU8::new(if paused { PAUSE } else { RUN })),
    );

    if let Some(db) = manager.db() {
        let _ = db
            .update_task_progress(
                &id,
                restored.downloaded_bytes,
                restored.total_bytes,
                0.0,
                &restored.status,
                restored.progress,
            )
            .await;
    }

    if paused {
        manager.events.download_progress(&restored);
        return;
    }

    manager.queue.lock().await.push_back(id);
    process_queue(manager.clone());
}

pub async fn start_download(
    manager: &DownloadManager,
    url: String,
    title: String,
    save_dir: Option<String>,
    artifact: Option<ResolvedArtifact>,
    driver_hardware_id: Option<String>,
) -> Result<DownloadTask, String> {
    create_download(
        manager,
        url,
        title,
        save_dir,
        artifact,
        driver_hardware_id,
    )
    .await
}

pub async fn pause_download(manager: &DownloadManager, id: String) -> Result<(), String> {
    let status = {
        let tasks = manager.tasks.lock().await;
        tasks
            .get(&id)
            .map(|task| task.status.clone())
            .ok_or("Task not found")?
    };

    if status == "paused" {
        return Ok(());
    }
    if !matches!(status.as_str(), "queued" | "downloading") {
        return Err(format!("A download that is {status} cannot be paused."));
    }

    if let Some(control) = control_of(manager, &id).await {
        control.store(PAUSE, Ordering::Relaxed);
    }
    if status == "queued" {
        let mut queue = manager.queue.lock().await;
        if let Some(pos) = queue.iter().position(|x| x == &id) {
            queue.remove(pos);
        }
    }

    // Set the status now so the interface reacts even if the server stalls
    // mid-chunk.
    set_status(manager, &id, "paused", None, None).await;
    Ok(())
}

pub async fn resume_download(manager: &DownloadManager, id: String) -> Result<(), String> {
    let (url, status, cancelled) = {
        let tasks = manager.tasks.lock().await;
        let task = tasks.get(&id).ok_or("Task not found")?;
        (
            task.url.clone(),
            task.status.clone(),
            task.status == "cancelled",
        )
    };

    if !matches!(status.as_str(), "paused" | "failed" | "cancelled") {
        return Err(format!("A download that is {status} cannot be resumed."));
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("Magnet links are not supported yet.".into());
    }

    // Wait for the previous transfer to stop before touching the `.part` file.
    if let Some(previous) = manager.handles.lock().await.remove(&id) {
        let _ = previous.await;
    }

    let control = Arc::new(AtomicU8::new(RUN));
    manager.controls.lock().await.insert(id.clone(), control.clone());

    let (path, downloaded, total, progress_value) = {
        let mut tasks = manager.tasks.lock().await;
        let task = tasks.get_mut(&id).ok_or("Task not found")?;
        task.status = "downloading".into();
        task.error = None;
        task.speed = 0.0;
        task.retry_count = 0;
        if cancelled {
            task.downloaded_bytes = 0;
            task.progress = 0.0;
        }
        (
            PathBuf::from(&task.path),
            task.downloaded_bytes,
            task.total_bytes,
            task.progress,
        )
    };

    if let Some(db) = manager.db() {
        let _ = db
            .update_task_progress(
                &id,
                downloaded,
                total,
                0.0,
                "downloading",
                progress_value,
            )
            .await;
    }
    report(manager, &id, false).await;

    let worker = manager.clone();
    let id_clone = id.clone();
    let handle = tokio::spawn(async move {
        download_with_retry(worker, id_clone, url, path, control).await;
    });
    manager.handles.lock().await.insert(id, handle);

    Ok(())
}

pub async fn cancel_download(manager: &DownloadManager, id: String) -> Result<(), String> {
    let status = {
        let tasks = manager.tasks.lock().await;
        tasks
            .get(&id)
            .map(|task| task.status.clone())
            .ok_or("Task not found")?
    };
    if status == "completed" {
        return Err("A completed download cannot be cancelled.".into());
    }

    if let Some(control) = control_of(manager, &id).await {
        control.store(CANCEL, Ordering::Relaxed);
    } else {
        manager
            .controls
            .lock()
            .await
            .insert(id.clone(), Arc::new(AtomicU8::new(CANCEL)));
    }

    // Remove from queue if still queued.
    {
        let mut queue = manager.queue.lock().await;
        if let Some(pos) = queue.iter().position(|x| x == &id) {
            queue.remove(pos);
        }
    }

    // A paused task has no running loop, and a stalled server may not reach the
    // next chunk for a long time, so stop the transfer here instead of waiting.
    if let Some(handle) = manager.handles.lock().await.remove(&id) {
        handle.abort();
        let _ = handle.await;
    }

    let path = {
        let tasks = manager.tasks.lock().await;
        tasks.get(&id).map(|task| PathBuf::from(&task.path))
    };
    if let Some(path) = path {
        let _ = tokio::fs::remove_file(part_path(&path)).await;
    }

    set_status(manager, &id, "cancelled", None, None).await;
    Ok(())
}

/// Remove a task from the list and delete its `.part` file.
///
/// A completed file is **not** deleted: it is the user's data, already in the
/// Downloads folder. Removing the row only forgets the task.
pub async fn delete_download(manager: &DownloadManager, id: String) -> Result<(), String> {
    if let Some(control) = control_of(manager, &id).await {
        control.store(CANCEL, Ordering::Relaxed);
    }
    {
        let mut queue = manager.queue.lock().await;
        if let Some(pos) = queue.iter().position(|x| x == &id) {
            queue.remove(pos);
        }
    }

    // Stop the transfer (if any) and wait until it has released the file.
    // Aborting drops the future, which closes the file handle, so removing the
    // `.part` below is safe on every platform.
    if let Some(handle) = manager.handles.lock().await.remove(&id) {
        handle.abort();
        let _ = handle.await;
    }

    let path = {
        let mut tasks = manager.tasks.lock().await;
        tasks.remove(&id).map(|task| PathBuf::from(task.path))
    };
    manager.controls.lock().await.remove(&id);

    if let Some(path) = path {
        let part = part_path(&path);
        let _ = tokio::fs::remove_file(&part).await;
    }

    if let Some(db) = manager.db() {
        let _ = db.delete_download_task(&id).await;
    }

    manager.events.download_removed(&id);
    Ok(())
}

pub async fn retry_download(manager: &DownloadManager, id: String) -> Result<(), String> {
    let (url, status) = {
        let tasks = manager.tasks.lock().await;
        let task = tasks.get(&id).ok_or("Task not found")?;
        (task.url.clone(), task.status.clone())
    };

    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("Magnet links are not supported yet.".into());
    }
    if matches!(status.as_str(), "queued" | "downloading" | "completed") {
        return Err(format!("A download that is {status} cannot be retried."));
    }

    if let Some(previous) = manager.handles.lock().await.remove(&id) {
        let _ = previous.await;
    }

    // Start from scratch: throw away any partial bytes.
    let path = {
        let tasks = manager.tasks.lock().await;
        tasks.get(&id).map(|task| PathBuf::from(&task.path))
    };
    if let Some(path) = path {
        let _ = tokio::fs::remove_file(part_path(&path)).await;
    }

    let control = Arc::new(AtomicU8::new(RUN));
    manager.controls.lock().await.insert(id.clone(), control);

    {
        let mut tasks = manager.tasks.lock().await;
        if let Some(task) = tasks.get_mut(&id) {
            task.status = "queued".into();
            task.error = None;
            task.retry_count = 0;
            task.downloaded_bytes = 0;
            task.progress = 0.0;
            task.speed = 0.0;
        }
    }

    if let Some(db) = manager.db() {
        let _ = db
            .update_task_progress(&id, 0, 0, 0.0, "queued", 0.0)
            .await;
    }

    manager.queue.lock().await.push_back(id.clone());
    process_queue(manager.clone());
    Ok(())
}

pub async fn get_downloads(manager: &DownloadManager) -> Result<Vec<DownloadTask>, String> {
    let tasks = manager.tasks.lock().await;
    let mut list: Vec<DownloadTask> = tasks.values().cloned().collect();
    list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(list)
}

pub fn default_download_dir() -> String {
    default_download_dir_path().to_string_lossy().to_string()
}

pub async fn set_download_dir(db: &Database, dir: String) -> Result<(), String> {
    // Ensure the directory exists
    let path = PathBuf::from(&dir);
    tokio::fs::create_dir_all(&path)
        .await
        .map_err(|e| format!("Failed to create download directory: {}", e))?;

    // Store the user's preferred download directory
    db.set_setting("download_dir", &dir)
        .await
        .map_err(|e| e.to_string())
}

pub async fn set_concurrency(
    limit: usize,
    manager: &DownloadManager,
    db: &Database,
) -> Result<(), String> {
    manager.set_concurrency(limit).await;
    // Also persist to settings
    db.set_setting("concurrent_downloads", &limit.to_string())
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_dir_is_portable_and_inside_downloads() {
        let dir = default_download_dir_path();
        let text = dir.to_string_lossy().to_lowercase();

        // Must be an absolute path and must not contain any machine-specific
        // legacy location such as ~/Work/lumen/downloads.
        assert!(dir.is_absolute(), "download dir must be absolute: {text}");
        assert!(
            !text.contains(r"work\lumen\downloads") && !text.contains("work/lumen/downloads"),
            "must not use the legacy hardcoded work dir: {text}"
        );
        assert!(
            dir.file_name().map(|n| n == "Lumen").unwrap_or(false),
            "download dir should end with a Lumen folder: {text}"
        );
    }

    #[test]
    fn partial_files_keep_the_extension() {
        let part = part_path(Path::new("/tmp/setup.exe"));
        assert_eq!(part, Path::new("/tmp/setup.exe.part"));
    }

    #[test]
    fn a_taken_name_gets_a_counter() {
        let dir = std::env::temp_dir().join(format!("lumen-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("app.zip"), b"x").unwrap();

        let path = unique_path(&dir, "app.zip");
        assert_eq!(path.file_name().unwrap().to_string_lossy(), "app (1).zip");

        std::fs::write(&path, b"x").unwrap();
        let next = unique_path(&dir, "app.zip");
        assert_eq!(next.file_name().unwrap().to_string_lossy(), "app (2).zip");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_orphaned_part_file_reserves_the_name() {
        let dir = std::env::temp_dir().join(format!("lumen-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        // A download killed before the app restarted leaves this behind.
        std::fs::write(dir.join("setup.exe.part"), b"x").unwrap();

        let path = unique_path(&dir, "setup.exe");
        assert_eq!(path.file_name().unwrap().to_string_lossy(), "setup (1).exe");
        assert!(
            !part_path(&path).exists(),
            "the new name must not reuse the orphaned part"
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_free_name_is_used_as_is() {
        let dir = std::env::temp_dir().join(format!("lumen-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = unique_path(&dir, "manual.pdf");
        assert_eq!(path.file_name().unwrap().to_string_lossy(), "manual.pdf");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// End-to-end download smoke test: resolves a real URL and writes the file
    /// into the OS downloads folder. Ignored by default; run with
    ///   cargo test --lib -- --ignored
    #[tokio::test]
    #[ignore = "hits the network and writes a file"]
    async fn live_download_writes_to_downloads_folder() {
        let url = crate::resolver::resolve(
            "https://github.com/tauri-apps/tauri",
            "GitHub",
        )
        .await
        .expect("resolve should return a direct asset url");
        assert!(url.url.starts_with("http"), "resolved url: {}", url.url);

        let dir = default_download_dir_path();
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let path = dir.join("lumen-download-selftest.bin");

        let client = http_client();
        let resp = client.get(&url.url).send().await.expect("request failed");
        assert!(resp.status().is_success(), "status {}", resp.status());

        let mut file = tokio::fs::File::create(&path).await.unwrap();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            file.write_all(&chunk.expect("chunk")).await.unwrap();
        }
        file.flush().await.unwrap();
        let _ = tokio::fs::remove_file(&path).await;
    }
}
