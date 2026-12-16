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
use crate::models::{DownloadTask, ResolvedArtifact};
use futures_util::StreamExt;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use tauri::{AppHandle, Emitter, Manager};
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
}

impl DownloadManager {
    pub fn new() -> Self {
        Self {
            tasks: Arc::new(Mutex::new(HashMap::new())),
            controls: Arc::new(Mutex::new(HashMap::new())),
            handles: Arc::new(Mutex::new(HashMap::new())),
            queue: Arc::new(Mutex::new(VecDeque::new())),
            semaphore: Arc::new(Mutex::new(Arc::new(Semaphore::new(3)))), // default 3 concurrent
        }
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
    app: &AppHandle,
    manager: &DownloadManager,
    id: &str,
    only_while_downloading: bool,
) {
    let tasks = manager.tasks.lock().await;
    if let Some(task) = tasks.get(id) {
        if only_while_downloading && task.status != "downloading" {
            return;
        }
        let _ = app.emit("download-progress", task.clone());
    }
}

/// Replace the task's status (and optional error/path), emit it, and persist it.
async fn set_status(
    app: &AppHandle,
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

    let _ = app.emit("download-progress", snapshot.clone());

    if let Some(db) = app.try_state::<crate::db::Database>() {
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
    app: &AppHandle,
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

    let _ = app.emit("download-progress", snapshot.clone());
    if let Some(db) = app.try_state::<crate::db::Database>() {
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

/// Transfer one URL to `<final_path>.part`, then atomically finalize it.
///
/// Returns `Err("paused")` or `Err("cancelled")` when the control flag asked
/// the transfer to stop; other errors are transient and retried by
/// [`download_with_retry`].
async fn download_file(
    app: &AppHandle,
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
            set_status(app, manager, id, "cancelled", None, None).await;
            return Err("cancelled".into());
        }
        PAUSE => {
            set_status(app, manager, id, "paused", None, None).await;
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

    let response = match request.send().await {
        Ok(response) => response,
        Err(error) => return Err(error.to_string()),
    };

    // The whole file is already on disk.
    if response.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        drop(response);
        match control.load(Ordering::Relaxed) {
            CANCEL => {
                let _ = tokio::fs::remove_file(&part).await;
                set_status(app, manager, id, "cancelled", None, None).await;
                return Err("cancelled".into());
            }
            PAUSE => {
                set_status(app, manager, id, "paused", None, None).await;
                return Err("paused".into());
            }
            _ => {}
        }
        finish(app, manager, id, &part, final_path.to_path_buf()).await?;
        return Ok(());
    }

    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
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
                set_status(app, manager, id, "cancelled", None, None).await;
                return Err("cancelled".into());
            }
            PAUSE => {
                let _ = file.flush().await;
                drop(file);
                // The command already set "paused"; keep the `.part` for resume.
                set_status(app, manager, id, "paused", None, None).await;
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
                    progress(app, manager, id, downloaded, total, speed).await;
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
            set_status(app, manager, id, "cancelled", None, None).await;
            return Err("cancelled".into());
        }
        PAUSE => {
            set_status(app, manager, id, "paused", None, None).await;
            return Err("paused".into());
        }
        _ => {}
    }

    finish(app, manager, id, &part, final_path.to_path_buf()).await
}

/// Move the completed `.part` to its final name (collision-safe) and mark the
/// task completed.
async fn finish(
    app: &AppHandle,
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

    set_status(app, manager, id, "completed", None, Some(target.clone())).await;

    // Trigger AV scan in background.
    if let Some(db) = app.try_state::<crate::db::Database>() {
        let scanner = AntivirusScanner::new(db.inner().clone());
        tokio::spawn(async move {
            let result = scanner.scan_file(&target).await;
            tracing::debug!("AV scan result for {}: {:?}", target.display(), result.result);
        });
    }

    Ok(())
}

/// Run one transfer with the retry/backoff policy of the queue.
async fn download_with_retry(
    app: AppHandle,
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
            download_file(&app, &manager, &id, &url, &final_path, &control).await;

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
                        &app,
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
    process_queue(app, manager);
}

fn process_queue(app: AppHandle, manager: DownloadManager) {
    let mgr = manager.clone();
    let app_clone = app.clone();

    tokio::spawn(async move {
        process_queue_inner(app_clone, mgr).await;
    });
}

async fn process_queue_inner(app: AppHandle, manager: DownloadManager) {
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

        if let Some(db) = app.try_state::<crate::db::Database>() {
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
        report(&app, &manager, &id, false).await;

        let worker = manager.clone();
        let app_clone = app.clone();
        let id_clone = id.clone();
        let url_clone = url.clone();
        let path_clone = final_path.clone();
        let control_clone = control.clone();

        let handle = tokio::spawn(async move {
            download_with_retry(
                app_clone,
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
    app: AppHandle,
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
    if let Some(db) = app.try_state::<crate::db::Database>() {
        let _ = db.save_download_task(&task).await;
    }

    process_queue(app, manager.clone());

    Ok(task)
}

/// Start a download from the driver installer, where the artifact context is
/// known to the backend (ADR-010).
pub async fn start_download_inner(
    app: AppHandle,
    manager: &DownloadManager,
    url: String,
    title: String,
    save_dir: Option<String>,
    driver_hardware_id: Option<String>,
) -> Result<DownloadTask, String> {
    create_download(
        app,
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
pub async fn restore_task(app: &AppHandle, manager: &DownloadManager, task: DownloadTask) {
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

    if let Some(db) = app.try_state::<crate::db::Database>() {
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
        let _ = app.emit("download-progress", restored);
        return;
    }

    manager.queue.lock().await.push_back(id);
    process_queue(app.clone(), manager.clone());
}

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    url: String,
    title: String,
    save_dir: Option<String>,
    artifact: Option<ResolvedArtifact>,
    driver_hardware_id: Option<String>,
) -> Result<DownloadTask, String> {
    let mgr = manager.inner().clone();
    create_download(
        app,
        &mgr,
        url,
        title,
        save_dir,
        artifact,
        driver_hardware_id,
    )
    .await
}

#[tauri::command]
pub async fn pause_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    id: String,
) -> Result<(), String> {
    let mgr = manager.inner().clone();
    let status = {
        let tasks = mgr.tasks.lock().await;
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

    if let Some(control) = control_of(&mgr, &id).await {
        control.store(PAUSE, Ordering::Relaxed);
    }
    if status == "queued" {
        let mut queue = mgr.queue.lock().await;
        if let Some(pos) = queue.iter().position(|x| x == &id) {
            queue.remove(pos);
        }
    }

    // Set the status now so the UI reacts even if the server stalls mid-chunk.
    set_status(&app, &mgr, &id, "paused", None, None).await;
    Ok(())
}

#[tauri::command]
pub async fn resume_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    id: String,
) -> Result<(), String> {
    let mgr = manager.inner().clone();
    let (url, status, cancelled) = {
        let tasks = mgr.tasks.lock().await;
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
    if let Some(previous) = mgr.handles.lock().await.remove(&id) {
        let _ = previous.await;
    }

    let control = Arc::new(AtomicU8::new(RUN));
    mgr.controls.lock().await.insert(id.clone(), control.clone());

    let (path, downloaded, total, progress_value) = {
        let mut tasks = mgr.tasks.lock().await;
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

    if let Some(db) = app.try_state::<crate::db::Database>() {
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
    report(&app, &mgr, &id, false).await;

    let worker = mgr.clone();
    let app_clone = app.clone();
    let id_clone = id.clone();
    let handle = tokio::spawn(async move {
        download_with_retry(app_clone, worker, id_clone, url, path, control).await;
    });
    mgr.handles.lock().await.insert(id, handle);

    Ok(())
}

#[tauri::command]
pub async fn cancel_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    id: String,
) -> Result<(), String> {
    let mgr = manager.inner().clone();
    let status = {
        let tasks = mgr.tasks.lock().await;
        tasks
            .get(&id)
            .map(|task| task.status.clone())
            .ok_or("Task not found")?
    };
    if status == "completed" {
        return Err("A completed download cannot be cancelled.".into());
    }

    if let Some(control) = control_of(&mgr, &id).await {
        control.store(CANCEL, Ordering::Relaxed);
    } else {
        mgr.controls
            .lock()
            .await
            .insert(id.clone(), Arc::new(AtomicU8::new(CANCEL)));
    }

    // Remove from queue if still queued.
    {
        let mut queue = mgr.queue.lock().await;
        if let Some(pos) = queue.iter().position(|x| x == &id) {
            queue.remove(pos);
        }
    }

    // A paused task has no running loop, and a stalled server may not reach the
    // next chunk for a long time, so stop the transfer here instead of waiting.
    if let Some(handle) = mgr.handles.lock().await.remove(&id) {
        handle.abort();
        let _ = handle.await;
    }

    let path = {
        let tasks = mgr.tasks.lock().await;
        tasks.get(&id).map(|task| PathBuf::from(&task.path))
    };
    if let Some(path) = path {
        let _ = tokio::fs::remove_file(part_path(&path)).await;
    }

    set_status(&app, &mgr, &id, "cancelled", None, None).await;
    Ok(())
}

/// Remove a task from the list and delete its `.part` file.
///
/// A completed file is **not** deleted: it is the user's data, already in the
/// Downloads folder. Removing the row only forgets the task.
#[tauri::command]
pub async fn delete_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    id: String,
) -> Result<(), String> {
    let mgr = manager.inner().clone();

    if let Some(control) = control_of(&mgr, &id).await {
        control.store(CANCEL, Ordering::Relaxed);
    }
    {
        let mut queue = mgr.queue.lock().await;
        if let Some(pos) = queue.iter().position(|x| x == &id) {
            queue.remove(pos);
        }
    }

    // Stop the transfer (if any) and wait until it has released the file.
    // Aborting drops the future, which closes the file handle, so removing the
    // `.part` below is safe on every platform.
    if let Some(handle) = mgr.handles.lock().await.remove(&id) {
        handle.abort();
        let _ = handle.await;
    }

    let path = {
        let mut tasks = mgr.tasks.lock().await;
        tasks.remove(&id).map(|task| PathBuf::from(task.path))
    };
    mgr.controls.lock().await.remove(&id);

    if let Some(path) = path {
        let part = part_path(&path);
        let _ = tokio::fs::remove_file(&part).await;
    }

    if let Some(db) = app.try_state::<crate::db::Database>() {
        let _ = db.delete_download_task(&id).await;
    }

    let _ = app.emit("download-removed", id);
    Ok(())
}

#[tauri::command]
pub async fn retry_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    id: String,
) -> Result<(), String> {
    let mgr = manager.inner().clone();
    let (url, status) = {
        let tasks = mgr.tasks.lock().await;
        let task = tasks.get(&id).ok_or("Task not found")?;
        (task.url.clone(), task.status.clone())
    };

    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("Magnet links are not supported yet.".into());
    }
    if matches!(status.as_str(), "queued" | "downloading" | "completed") {
        return Err(format!("A download that is {status} cannot be retried."));
    }

    if let Some(previous) = mgr.handles.lock().await.remove(&id) {
        let _ = previous.await;
    }

    // Start from scratch: throw away any partial bytes.
    let path = {
        let tasks = mgr.tasks.lock().await;
        tasks.get(&id).map(|task| PathBuf::from(&task.path))
    };
    if let Some(path) = path {
        let _ = tokio::fs::remove_file(part_path(&path)).await;
    }

    let control = Arc::new(AtomicU8::new(RUN));
    mgr.controls.lock().await.insert(id.clone(), control);

    {
        let mut tasks = mgr.tasks.lock().await;
        if let Some(task) = tasks.get_mut(&id) {
            task.status = "queued".into();
            task.error = None;
            task.retry_count = 0;
            task.downloaded_bytes = 0;
            task.progress = 0.0;
            task.speed = 0.0;
        }
    }

    if let Some(db) = app.try_state::<crate::db::Database>() {
        let _ = db
            .update_task_progress(&id, 0, 0, 0.0, "queued", 0.0)
            .await;
    }

    mgr.queue.lock().await.push_back(id.clone());
    process_queue(app, mgr);
    Ok(())
}

#[tauri::command]
pub async fn get_downloads(
    manager: tauri::State<'_, DownloadManager>,
) -> Result<Vec<DownloadTask>, String> {
    let tasks = manager.tasks.lock().await;
    let mut list: Vec<DownloadTask> = tasks.values().cloned().collect();
    list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(list)
}

#[tauri::command]
pub fn default_download_dir() -> String {
    default_download_dir_path().to_string_lossy().to_string()
}

#[tauri::command]
pub async fn set_download_dir(dir: String, app: tauri::AppHandle) -> Result<(), String> {
    // Ensure the directory exists
    let path = PathBuf::from(&dir);
    tokio::fs::create_dir_all(&path)
        .await
        .map_err(|e| format!("Failed to create download directory: {}", e))?;

    // Store the user's preferred download directory
    let db = app.state::<crate::db::Database>();
    db.set_setting("download_dir", &dir).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_concurrency(limit: usize, manager: tauri::State<'_, DownloadManager>, app: tauri::AppHandle) -> Result<(), String> {
    manager.set_concurrency(limit).await;
    // Also persist to settings
    let db = app.state::<crate::db::Database>();
    db.set_setting("concurrent_downloads", &limit.to_string()).await.map_err(|e| e.to_string())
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
