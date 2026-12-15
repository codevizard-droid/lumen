use crate::antivirus::AntivirusScanner;
use crate::models::{DownloadTask, ResolvedArtifact};
use futures_util::StreamExt;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;
use tokio::sync::{Mutex, Semaphore};

#[derive(Clone)]
pub struct DownloadManager {
    pub tasks: Arc<Mutex<HashMap<String, DownloadTask>>>,
    pub cancels: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    pub queue: Arc<Mutex<VecDeque<String>>>, // task IDs in order
    pub semaphore: Arc<Mutex<Arc<Semaphore>>>, // dynamically changeable concurrency limit
}

impl DownloadManager {
    pub fn new() -> Self {
        Self {
            tasks: Arc::new(Mutex::new(HashMap::new())),
            cancels: Arc::new(Mutex::new(HashMap::new())),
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

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
        )
        .timeout(std::time::Duration::from_secs(3600))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

async fn update_task(
    app: &AppHandle,
    manager: &DownloadManager,
    id: &str,
    downloaded: u64,
    total: u64,
    speed: f64,
    status: &str,
) {
    let mut tasks = manager.tasks.lock().await;
    if let Some(task) = tasks.get_mut(id) {
        task.downloaded_bytes = downloaded;
        if total > 0 {
            task.total_bytes = total;
        }
        task.speed = speed;
        task.status = status.to_string();
        task.progress = if task.total_bytes > 0 {
            ((downloaded as f64 / task.total_bytes as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let _ = app.emit("download-progress", task.clone());
        
        // Persist to database
        if let Some(db) = app.try_state::<crate::db::Database>() {
            let _ = db.update_task_progress(id, downloaded, total, speed, status, task.progress).await;
        }
    }
}

async fn set_error(manager: &DownloadManager, app: &AppHandle, id: &str, error: String) {
    let mut tasks = manager.tasks.lock().await;
    if let Some(task) = tasks.get_mut(id) {
        task.status = "failed".into();
        task.error = Some(error.clone());
        task.speed = 0.0;
        let _ = app.emit("download-progress", task.clone());
    }
    
    // Persist to database
    if let Some(db) = app.try_state::<crate::db::Database>() {
        let _ = db.mark_task_failed(id, &error).await;
    }
}

/// Download to a `.part` file, then atomic rename on completion.
/// Returns Ok(()) on success, Err(String) on failure.
async fn download_file_once(
    app: &AppHandle,
    manager: &DownloadManager,
    id: &str,
    url: &str,
    final_path: &PathBuf,
    cancel: &Arc<AtomicBool>,
) -> Result<(u64, u64), String> {
    let client = http_client();

    // Determine paths
    let part_path = final_path.with_extension(
        final_path.extension().map_or("part".to_string(), |e| format!("{}.part", e.to_string_lossy()))
    );
    // If the file already has .part extension, just use .part.part to avoid confusion
    let part_path = if part_path.extension().map_or(false, |e| e == "part") {
        final_path.with_extension("part")
    } else {
        part_path
    };

    let existing = tokio::fs::metadata(&part_path)
        .await
        .map(|m| m.len())
        .unwrap_or(0);

    let mut req = client.get(url);
    if existing > 0 {
        req = req.header("Range", format!("bytes={}-", existing));
    }

    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            return Err(e.to_string());
        }
    };

    if resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        // Already complete
        let total = existing;
        update_task(app, manager, id, total, total, 0.0, "completed").await;
        
        // Atomic rename .part -> final
        if part_path.exists() {
            let _ = tokio::fs::rename(&part_path, final_path).await;
        }
        return Ok((total, total));
    }

    if !resp.status().is_success() && resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(format!("HTTP {}", resp.status()));
    }

    let total = if existing > 0 {
        resp.content_length()
            .map(|l| l + existing)
            .unwrap_or(existing)
    } else {
        resp.content_length().unwrap_or(0)
    };

    // Create parent directory
    if let Some(parent) = part_path.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }

    let mut file = match tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&part_path)
        .await
    {
        Ok(f) => f,
        Err(e) => {
            return Err(e.to_string());
        }
    };

    let mut stream = resp.bytes_stream();
    let mut downloaded = existing;
    let mut last_update = std::time::Instant::now();
    let mut last_bytes = downloaded;

    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::Relaxed) {
            update_task(app, manager, id, downloaded, total, 0.0, "paused").await;
            return Err("paused".into());
        }

        match chunk {
            Ok(bytes) => {
                if let Err(e) = file.write_all(&bytes).await {
                    return Err(e.to_string());
                }
                downloaded += bytes.len() as u64;

                if last_update.elapsed().as_millis() > 250 {
                    let elapsed = last_update.elapsed().as_secs_f64();
                    let speed = if elapsed > 0.0 {
                        (downloaded - last_bytes) as f64 / elapsed
                    } else {
                        0.0
                    };
                    update_task(
                        app,
                        manager,
                        id,
                        downloaded,
                        total,
                        speed,
                        "downloading",
                    )
                    .await;
                    last_update = std::time::Instant::now();
                    last_bytes = downloaded;
                }
            }
            Err(e) => {
                return Err(e.to_string());
            }
        }
    }

    // Flush and fsync
    let _ = file.flush().await;
    let _ = file.sync_all().await;
    drop(file);

    // Atomic rename .part -> final
    if let Err(e) = tokio::fs::rename(&part_path, final_path).await {
        return Err(format!("Failed to finalize file: {}", e));
    }

    update_task(app, manager, id, downloaded, total, 0.0, "completed").await;
    
    // Mark as completed in database
    if let Some(db) = app.try_state::<crate::db::Database>() {
        let _ = db.mark_task_completed(id).await;
        
        // Trigger AV scan in background
        let scanner = AntivirusScanner::new(db.inner().clone());
        let final_path_clone = final_path.clone();
        tokio::spawn(async move {
            let result = scanner.scan_file(&final_path_clone).await;
            tracing::debug!("AV scan result for {}: {:?}", final_path_clone.display(), result.result);
        });
    }
    
    Ok((downloaded, total))
}

async fn download_with_retry(
    app: AppHandle,
    manager: DownloadManager,
    id: String,
    url: String,
    final_path: PathBuf,
    cancel: Arc<AtomicBool>,
) {
    // Acquire semaphore for this download
    let semaphore = manager.get_semaphore().await;
    let _permit = semaphore.acquire_owned().await.expect("semaphore closed");
    
    let max_retries = 3;
    let mut retry_count = 0;
    
    loop {
        // Update retry count in task
        {
            let mut tasks = manager.tasks.lock().await;
            if let Some(task) = tasks.get_mut(&id) {
                task.retry_count = retry_count;
            }
        }
        
        let result = download_file_once(&app, &manager, &id, &url, &final_path, &cancel).await;
        
        match result {
            Ok(_) => {
                // Success - already marked completed by download_file_once
                break;
            }
            Err(e) if e == "paused" => {
                // Paused - don't retry, but release semaphore
                break;
            }
            Err(e) => {
                retry_count += 1;
                if retry_count > max_retries {
                    set_error(&manager, &app, &id, format!("Failed after {} retries: {}", max_retries, e)).await;
                    break;
                }
                
                // Update task with retry count
                {
                    let mut tasks = manager.tasks.lock().await;
                    if let Some(task) = tasks.get_mut(&id) {
                        task.retry_count = retry_count;
                        task.status = "downloading".into();
                        task.error = None;
                    }
                }
                
                // Exponential backoff: 500ms, 1s, 2s
                let delay_ms = 500 * (2_u64.pow(retry_count - 1));
                tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                
                // Continue loop for retry
                continue;
            }
        }
    }
    
    // Semaphore released here when _permit drops
    // Process next in queue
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

        let (url, final_path, cancel) = {
            let mut tasks = manager.tasks.lock().await;
            if let Some(task) = tasks.get_mut(&id) {
                task.status = "downloading".into();
                let cancel = manager.cancels.lock().await.get(&id).cloned();
                (task.url.clone(), PathBuf::from(&task.path), cancel)
            } else {
                continue; // Task not found, process next
            }
        };

        if let Some(cancel) = cancel {
            let mgr = manager.clone();
            let app_clone = app.clone();
            let id_clone = id.clone();
            let url_clone = url.clone();
            let path_clone = final_path.clone();
            let cancel_clone = cancel.clone();

            tokio::spawn(async move {
                download_with_retry(app_clone, mgr, id_clone, url_clone, path_clone, cancel_clone).await;
            });
        }
        // If no cancel, continue loop to process next
    }
}

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    url: String,
    title: String,
    save_dir: Option<String>,
    artifact: ResolvedArtifact,
) -> Result<DownloadTask, String> {
    if url.starts_with("magnet:") {
        return Err(
            "Magnet links are not supported by the built-in HTTP downloader yet. Use the copy button."
                .into(),
        );
    }

    let id = uuid::Uuid::new_v4().to_string();
    let dir = save_dir
        .map(PathBuf::from)
        .unwrap_or_else(default_download_dir_path);

    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| e.to_string())?;

    let safe_title = sanitize_filename::sanitize(&title);
    let final_path = dir.join(&safe_title);
    
    // Handle collision: if file exists, add (1), (2), etc.
    let mut final_path = final_path;
    let mut counter = 1;
    while final_path.exists() {
        let stem = final_path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
        let ext = final_path.extension().and_then(|s| s.to_str()).unwrap_or("");
        let new_name = if ext.is_empty() {
            format!("{} ({})", stem, counter)
        } else {
            format!("{} ({}).{}", stem, counter, ext)
        };
        final_path = dir.join(new_name);
        counter += 1;
    }

    let now = chrono::Utc::now();
    let task = DownloadTask {
        id: id.clone(),
        title: title.clone(),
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
        created_at: Some(now),
        completed_at: None,
    };

    manager.tasks.lock().await.insert(id.clone(), task.clone());
    manager.queue.lock().await.push_back(id.clone());

    // Save to database
    if let Some(db) = app.try_state::<crate::db::Database>() {
        let _ = db.save_download_task(&task).await;
    }

    let cancel = Arc::new(AtomicBool::new(false));
    manager
        .cancels
        .lock()
        .await
        .insert(id.clone(), cancel.clone());

    let mgr = manager.inner().clone();
    let app_clone = app.clone();
    
    // Process queue
    process_queue(app_clone, mgr);

    Ok(task)
}

#[tauri::command]
pub async fn pause_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    id: String,
) -> Result<(), String> {
    let cancels = manager.cancels.lock().await;
    if let Some(c) = cancels.get(&id) {
        c.store(true, Ordering::Relaxed);
    }
    drop(cancels);

    let mut tasks = manager.tasks.lock().await;
    if let Some(task) = tasks.get_mut(&id) {
        task.status = "paused".into();
        task.speed = 0.0;
        let _ = app.emit("download-progress", task.clone());
    }
    Ok(())
}

#[tauri::command]
pub async fn resume_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    id: String,
) -> Result<(), String> {
    let (url, path) = {
        let tasks = manager.tasks.lock().await;
        let task = tasks.get(&id).ok_or("Task not found")?;
        (task.url.clone(), PathBuf::from(&task.path))
    };

    if url.starts_with("magnet:") {
        return Err("Magnet links are not supported yet".into());
    }

    let cancel = Arc::new(AtomicBool::new(false));
    manager
        .cancels
        .lock()
        .await
        .insert(id.clone(), cancel.clone());

    {
        let mut tasks = manager.tasks.lock().await;
        if let Some(task) = tasks.get_mut(&id) {
            task.status = "downloading".into();
            task.error = None;
            task.retry_count = 0;
        }
    }

    let mgr = manager.inner().clone();
    let app_clone = app.clone();
    let id_clone = id.clone();

    tokio::spawn(async move {
        download_with_retry(app_clone, mgr, id_clone, url, path, cancel).await;
    });

    Ok(())
}

#[tauri::command]
pub async fn cancel_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    id: String,
) -> Result<(), String> {
    let cancels = manager.cancels.lock().await;
    if let Some(c) = cancels.get(&id) {
        c.store(true, Ordering::Relaxed);
    }
    drop(cancels);

    let mut tasks = manager.tasks.lock().await;
    if let Some(task) = tasks.get_mut(&id) {
        task.status = "cancelled".into();
        task.speed = 0.0;
        
        // Remove .part file if exists
        let part_path = PathBuf::from(&task.path).with_extension("part");
        if part_path.exists() {
            let _ = tokio::fs::remove_file(&part_path).await;
        }
        // Also check for the alternate .part extension
        let part_path2 = PathBuf::from(&task.path).with_extension(
            PathBuf::from(&task.path).extension().map_or("part".to_string(), |e| format!("{}.part", e.to_string_lossy()))
        );
        if part_path2.exists() && part_path2 != part_path {
            let _ = tokio::fs::remove_file(&part_path2).await;
        }
        
        let _ = app.emit("download-progress", task.clone());
    }
    
    // Remove from queue if still queued
    let mut queue = manager.queue.lock().await;
    if let Some(pos) = queue.iter().position(|x| x == &id) {
        queue.remove(pos);
    }
    
    // Persist to database
    if let Some(db) = app.try_state::<crate::db::Database>() {
        let _ = db.mark_task_failed(&id, "Cancelled by user").await;
    }
    
    Ok(())
}

#[tauri::command]
pub async fn retry_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    id: String,
) -> Result<(), String> {
    let (url, _path) = {
        let tasks = manager.tasks.lock().await;
        let task = tasks.get(&id).ok_or("Task not found")?;
        (task.url.clone(), PathBuf::from(&task.path))
    };

    if url.starts_with("magnet:") {
        return Err("Magnet links are not supported yet".into());
    }

    let cancel = Arc::new(AtomicBool::new(false));
    manager
        .cancels
        .lock()
        .await
        .insert(id.clone(), cancel.clone());

    {
        let mut tasks = manager.tasks.lock().await;
        if let Some(task) = tasks.get_mut(&id) {
            task.status = "queued".into();
            task.error = None;
            task.retry_count = 0;
            task.downloaded_bytes = 0;
            task.progress = 0.0;
        }
    }

    manager.queue.lock().await.push_back(id.clone());
    let mgr = manager.inner().clone();
    let app_clone = app.clone();
    
    // Persist to database
    if let Some(db) = app.try_state::<crate::db::Database>() {
        let _ = db.update_task_progress(&id, 0, 0, 0.0, "queued", 0.0).await;
    }
    
    process_queue(app_clone, mgr);

    Ok(())
}

#[tauri::command]
pub async fn get_downloads(
    manager: tauri::State<'_, DownloadManager>,
) -> Result<Vec<DownloadTask>, String> {
    let tasks = manager.tasks.lock().await;
    Ok(tasks.values().cloned().collect())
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
    use futures_util::StreamExt;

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
        let mut written: u64 = 0;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.expect("chunk error");
            file.write_all(&chunk).await.unwrap();
            written += chunk.len() as u64;
        }
        file.flush().await.unwrap();

        let on_disk = tokio::fs::metadata(&path).await.unwrap().len();
        assert!(written > 0, "nothing was downloaded");
        assert_eq!(written, on_disk, "bytes written must match file size");
        println!("downloaded {on_disk} bytes to {}", path.display());

        let _ = tokio::fs::remove_file(&path).await;
    }
}