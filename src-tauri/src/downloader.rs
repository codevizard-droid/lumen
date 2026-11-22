use crate::models::DownloadTask;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct DownloadManager {
    pub tasks: Arc<Mutex<HashMap<String, DownloadTask>>>,
    pub cancels: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl DownloadManager {
    pub fn new() -> Self {
        Self {
            tasks: Arc::new(Mutex::new(HashMap::new())),
            cancels: Arc::new(Mutex::new(HashMap::new())),
        }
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
    }
}

async fn set_error(manager: &DownloadManager, app: &AppHandle, id: &str, error: String) {
    let mut tasks = manager.tasks.lock().await;
    if let Some(task) = tasks.get_mut(id) {
        task.status = "failed".into();
        task.error = Some(error);
        task.speed = 0.0;
        let _ = app.emit("download-progress", task.clone());
    }
}

async fn download_file(
    app: AppHandle,
    manager: DownloadManager,
    id: String,
    url: String,
    path: PathBuf,
    cancel: Arc<AtomicBool>,
) {
    let client = http_client();

    let existing = tokio::fs::metadata(&path)
        .await
        .map(|m| m.len())
        .unwrap_or(0);

    let mut req = client.get(&url);
    if existing > 0 {
        req = req.header("Range", format!("bytes={}-", existing));
    }

    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            set_error(&manager, &app, &id, e.to_string()).await;
            return;
        }
    };

    if resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        let total = existing;
        update_task(&app, &manager, &id, total, total, 0.0, "completed").await;
        return;
    }

    if !resp.status().is_success() && resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        set_error(
            &manager,
            &app,
            &id,
            format!("HTTP {}", resp.status()),
        )
        .await;
        return;
    }

    let total = if existing > 0 {
        resp.content_length()
            .map(|l| l + existing)
            .unwrap_or(existing)
    } else {
        resp.content_length().unwrap_or(0)
    };

    let mut file = match tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .await
    {
        Ok(f) => f,
        Err(e) => {
            set_error(&manager, &app, &id, e.to_string()).await;
            return;
        }
    };

    let mut stream = resp.bytes_stream();
    let mut downloaded = existing;
    let mut last_update = std::time::Instant::now();
    let mut last_bytes = downloaded;

    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::Relaxed) {
            update_task(&app, &manager, &id, downloaded, total, 0.0, "paused").await;
            return;
        }

        match chunk {
            Ok(bytes) => {
                if let Err(e) = file.write_all(&bytes).await {
                    set_error(&manager, &app, &id, e.to_string()).await;
                    return;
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
                        &app,
                        &manager,
                        &id,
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
                set_error(&manager, &app, &id, e.to_string()).await;
                return;
            }
        }
    }

    update_task(&app, &manager, &id, downloaded, total, 0.0, "completed").await;
}

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    url: String,
    title: String,
    save_dir: Option<String>,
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
    let path = dir.join(&safe_title);

    let task = DownloadTask {
        id: id.clone(),
        title: title.clone(),
        url: url.clone(),
        total_bytes: 0,
        downloaded_bytes: 0,
        status: "downloading".into(),
        speed: 0.0,
        path: path.to_string_lossy().to_string(),
        error: None,
        progress: 0.0,
    };

    manager.tasks.lock().await.insert(id.clone(), task.clone());

    let cancel = Arc::new(AtomicBool::new(false));
    manager
        .cancels
        .lock()
        .await
        .insert(id.clone(), cancel.clone());

    let mgr = manager.inner().clone();
    let app_clone = app.clone();
    let id_clone = id.clone();

    tokio::spawn(async move {
        download_file(app_clone, mgr, id_clone, url, path, cancel).await;
    });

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
        }
    }

    let mgr = manager.inner().clone();
    let app_clone = app.clone();
    let id_clone = id.clone();

    tokio::spawn(async move {
        download_file(app_clone, mgr, id_clone, url, path, cancel).await;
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
        let path = task.path.clone();
        let _ = tokio::fs::remove_file(&path).await;
        let _ = app.emit("download-progress", task.clone());
    }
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
        assert!(url.starts_with("http"), "resolved url: {url}");

        let dir = default_download_dir_path();
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let path = dir.join("lumen-download-selftest.bin");

        let client = http_client();
        let resp = client.get(&url).send().await.expect("request failed");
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
