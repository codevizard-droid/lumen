//! Thin Tauri adapter (ADR-015, Stage 1).
//!
//! Every command delegates to `lumen-core`; this crate only owns the Tauri
//! window/plugins, maps core [`EventSink`] callbacks to the event names the
//! existing React frontend listens to, and supplies Tauri's app-data path.
//! It will be replaced by the Slint shell in Stages 2–8.

mod app_updater;

use lumen_core::antivirus::AntivirusScanner;
use lumen_core::events::{DriverLogEvent, DriverStatusEvent, EventSink};
use lumen_core::models::{
    DownloadTask, FileGroup, ProviderStatus, ResolvedArtifact, TorrentTask,
};
use lumen_core::Core;
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

struct TauriEvents {
    app: AppHandle,
}

impl EventSink for TauriEvents {
    fn download_progress(&self, task: &DownloadTask) {
        let _ = self.app.emit("download-progress", task.clone());
    }

    fn download_removed(&self, id: &str) {
        let _ = self.app.emit("download-removed", id);
    }

    fn torrent_progress(&self, task: &TorrentTask) {
        let _ = self.app.emit("torrent-progress", task.clone());
    }

    fn driver_status(&self, event: &DriverStatusEvent) {
        let _ = self.app.emit("driver-install-status", event.clone());
    }

    fn driver_log(&self, event: &DriverLogEvent) {
        let _ = self.app.emit("driver-install-log", event.clone());
    }
}

/// The backend is managed once its async initialization finishes; before
/// that, commands fail cleanly instead of panicking.
fn core(app: &AppHandle) -> Result<Arc<Core>, String> {
    app.try_state::<Arc<Core>>()
        .map(|state| state.inner().clone())
        .ok_or_else(|| "Backend is still starting.".to_string())
}

// ===== Search & drivers =====

#[tauri::command]
async fn search(query: String, category: Option<String>) -> Result<Vec<FileGroup>, String> {
    lumen_core::search(query, category).await
}

#[tauri::command]
async fn search_with_status(
    query: String,
    category: Option<String>,
) -> Result<(Vec<FileGroup>, Vec<ProviderStatus>), String> {
    lumen_core::search_with_status(query, category).await
}

#[tauri::command]
async fn search_drivers(
    hardware_id: String,
) -> Result<Vec<lumen_core::search::driver::DriverDetail>, String> {
    lumen_core::search_drivers(hardware_id).await
}

#[tauri::command]
async fn check_driver_updates(
    hardware_id: String,
) -> Result<Vec<lumen_core::search::driver::DriverDetail>, String> {
    lumen_core::search_drivers(hardware_id).await
}

#[tauri::command]
async fn prepare_driver_install(
    app: AppHandle,
    hardware_id: String,
) -> Result<lumen_core::installer::InstallPlan, String> {
    let core = core(&app)?;
    lumen_core::installer::prepare(&core.downloads, &hardware_id).await
}

#[tauri::command]
async fn install_driver(
    app: AppHandle,
    hardware_id: String,
    expected_url: String,
) -> Result<lumen_core::installer::InstallOutcome, String> {
    let core = core(&app)?;
    lumen_core::installer::install(&core.downloads, &hardware_id, &expected_url).await
}

#[tauri::command]
fn get_system_devices() -> Result<Vec<lumen_core::device::DeviceItem>, String> {
    Ok(lumen_core::device::enumerate())
}

#[tauri::command]
fn get_platform_info() -> lumen_core::device::PlatformInfo {
    lumen_core::device::platform_info()
}

#[tauri::command]
async fn check_software_updates() -> Result<lumen_core::updates::UpdateCheckResult, String> {
    Ok(lumen_core::updates::check_software_updates().await)
}

#[tauri::command]
async fn get_software_inventory() -> Result<lumen_core::inventory::InventoryResult, String> {
    Ok(lumen_core::inventory::get_software_inventory().await)
}

#[tauri::command]
async fn resolve_download(url: String, source: String) -> Result<ResolvedArtifact, String> {
    lumen_core::resolve_download(url, source).await
}

// ===== Downloads =====

#[tauri::command]
async fn start_download(
    app: AppHandle,
    url: String,
    title: String,
    save_dir: Option<String>,
    artifact: Option<ResolvedArtifact>,
    driver_hardware_id: Option<String>,
) -> Result<DownloadTask, String> {
    let core = core(&app)?;
    lumen_core::downloader::start_download(
        &core.downloads,
        url,
        title,
        save_dir,
        artifact,
        driver_hardware_id,
    )
    .await
}

#[tauri::command]
async fn pause_download(app: AppHandle, id: String) -> Result<(), String> {
    let core = core(&app)?;
    lumen_core::downloader::pause_download(&core.downloads, id).await
}

#[tauri::command]
async fn resume_download(app: AppHandle, id: String) -> Result<(), String> {
    let core = core(&app)?;
    lumen_core::downloader::resume_download(&core.downloads, id).await
}

#[tauri::command]
async fn cancel_download(app: AppHandle, id: String) -> Result<(), String> {
    let core = core(&app)?;
    lumen_core::downloader::cancel_download(&core.downloads, id).await
}

#[tauri::command]
async fn delete_download(app: AppHandle, id: String) -> Result<(), String> {
    let core = core(&app)?;
    lumen_core::downloader::delete_download(&core.downloads, id).await
}

#[tauri::command]
async fn retry_download(app: AppHandle, id: String) -> Result<(), String> {
    let core = core(&app)?;
    lumen_core::downloader::retry_download(&core.downloads, id).await
}

#[tauri::command]
async fn get_downloads(app: AppHandle) -> Result<Vec<DownloadTask>, String> {
    let core = core(&app)?;
    lumen_core::downloader::get_downloads(&core.downloads).await
}

#[tauri::command]
fn default_download_dir() -> String {
    lumen_core::downloader::default_download_dir()
}

#[tauri::command]
async fn set_download_dir(app: AppHandle, dir: String) -> Result<(), String> {
    let core = core(&app)?;
    lumen_core::downloader::set_download_dir(&core.db, dir).await
}

#[tauri::command]
async fn set_concurrency(app: AppHandle, limit: usize) -> Result<(), String> {
    let core = core(&app)?;
    lumen_core::downloader::set_concurrency(limit, &core.downloads, &core.db).await
}

// ===== SQLite / settings =====

#[tauri::command]
async fn db_get_downloads(app: AppHandle) -> Result<Vec<DownloadTask>, String> {
    let core = core(&app)?;
    core.db
        .get_all_download_tasks()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn db_get_search_history(
    app: AppHandle,
    limit: Option<i64>,
) -> Result<Vec<lumen_core::db::SearchHistoryEntry>, String> {
    let core = core(&app)?;
    core.db
        .get_search_history(limit.unwrap_or(50))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn db_clear_search_history(app: AppHandle) -> Result<(), String> {
    let core = core(&app)?;
    core.db
        .clear_search_history()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn db_get_setting(app: AppHandle, key: String) -> Result<Option<String>, String> {
    let core = core(&app)?;
    core.db.get_setting(&key).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn db_set_setting(app: AppHandle, key: String, value: String) -> Result<(), String> {
    let core = core(&app)?;
    core.db
        .set_setting(&key, &value)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn db_get_all_settings(
    app: AppHandle,
) -> Result<std::collections::HashMap<String, String>, String> {
    let core = core(&app)?;
    let settings = core
        .db
        .get_all_settings()
        .await
        .map_err(|e| e.to_string())?;
    Ok(settings.into_iter().map(|s| (s.key, s.value)).collect())
}

#[tauri::command]
async fn read_file(_app: AppHandle, path: String) -> Result<String, String> {
    tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn write_file(_app: AppHandle, path: String, content: String) -> Result<(), String> {
    tokio::fs::write(&path, content)
        .await
        .map_err(|e| e.to_string())
}

// ===== Antivirus =====

#[tauri::command]
async fn av_scan_file(
    app: AppHandle,
    path: String,
) -> Result<lumen_core::antivirus::ScanResult, String> {
    let core = core(&app)?;
    let scanner = AntivirusScanner::new(core.db.clone());
    Ok(scanner.scan_file(Path::new(&path)).await)
}

#[tauri::command]
async fn av_get_cache_stats(app: AppHandle) -> Result<serde_json::Value, String> {
    let core = core(&app)?;
    core.db
        .get_av_cache_stats()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn av_clear_cache(app: AppHandle) -> Result<(), String> {
    let core = core(&app)?;
    core.db.clear_av_cache().await.map_err(|e| e.to_string())
}

// ===== Torrents =====

#[tauri::command]
async fn torrent_start(
    app: AppHandle,
    magnet_url: String,
    save_dir: Option<String>,
) -> Result<String, String> {
    let core = core(&app)?;
    lumen_core::torrent::torrent_start(&core.torrents, magnet_url, save_dir).await
}

#[tauri::command]
async fn torrent_pause(app: AppHandle, task_id: String) -> Result<(), String> {
    let core = core(&app)?;
    core.torrents.pause_torrent(&task_id).await
}

#[tauri::command]
async fn torrent_resume(app: AppHandle, task_id: String) -> Result<(), String> {
    let core = core(&app)?;
    core.torrents.resume_torrent(&task_id).await
}

#[tauri::command]
async fn torrent_cancel(
    app: AppHandle,
    task_id: String,
    delete_files: Option<bool>,
) -> Result<(), String> {
    let core = core(&app)?;
    core.torrents
        .cancel_torrent(&task_id, delete_files.unwrap_or(false))
        .await
}

#[tauri::command]
async fn torrent_set_priority(
    app: AppHandle,
    task_id: String,
    file_index: usize,
    priority: u8,
) -> Result<(), String> {
    let core = core(&app)?;
    core.torrents
        .set_file_priority(&task_id, file_index, priority)
        .await
}

#[tauri::command]
async fn torrent_details(
    app: AppHandle,
    task_id: String,
) -> Result<lumen_core::torrent::TorrentDetails, String> {
    let core = core(&app)?;
    core.torrents.get_torrent_details(&task_id).await
}

#[tauri::command]
async fn get_torrents(app: AppHandle) -> Result<Vec<TorrentTask>, String> {
    let core = core(&app)?;
    core.torrents.get_all_torrents().await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let data_dir = match app_handle.path().app_data_dir() {
                    Ok(dir) => dir,
                    Err(error) => {
                        tracing::error!("Cannot resolve app data directory: {error}");
                        return;
                    }
                };
                let events: Arc<dyn EventSink> = Arc::new(TauriEvents {
                    app: app_handle.clone(),
                });
                match Core::open(&data_dir, events).await {
                    Ok(core) => {
                        app_handle.manage(core.clone());
                        core.restore().await;
                    }
                    Err(error) => {
                        tracing::error!("Failed to initialize Lumen backend: {error}");
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            search,
            search_with_status,
            search_drivers,
            prepare_driver_install,
            install_driver,
            get_system_devices,
            get_platform_info,
            check_driver_updates,
            check_software_updates,
            get_software_inventory,
            app_updater::get_lumen_version,
            app_updater::check_lumen_update,
            app_updater::install_lumen_update,
            resolve_download,
            start_download,
            pause_download,
            resume_download,
            cancel_download,
            delete_download,
            retry_download,
            get_downloads,
            default_download_dir,
            set_download_dir,
            set_concurrency,
            db_get_downloads,
            db_get_search_history,
            db_clear_search_history,
            db_get_setting,
            db_set_setting,
            db_get_all_settings,
            read_file,
            write_file,
            av_scan_file,
            av_get_cache_stats,
            av_clear_cache,
            torrent_start,
            torrent_pause,
            torrent_resume,
            torrent_cancel,
            torrent_set_priority,
            torrent_details,
            get_torrents,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
