mod antivirus;
mod db;
mod device;
mod downloader;
mod inventory;
mod models;
mod ranking;
mod resolver;
mod search;
mod security;
mod torrent;
mod updates;

use antivirus::{av_scan_file, av_get_cache_stats, av_clear_cache};
use db::Database;
use device::DeviceScanner;
use downloader::DownloadManager;
use models::{FileGroup, ProviderStatus, ResolvedArtifact};
use search::driver::{DeviceItem, DriverDetail, DriverEngine};
use search::SearchEngine;
use tauri::Manager;
use torrent::{TorrentManager, torrent_start, torrent_pause, torrent_resume, torrent_cancel, torrent_set_priority, torrent_details, get_torrents};
use tauri_plugin_updater::UpdaterExt;

#[tauri::command]
async fn search(query: String, category: Option<String>) -> Result<Vec<FileGroup>, String> {
    if category.as_deref() == Some("driver") {
        let client = reqwest::Client::builder()
            .user_agent(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
            )
            .timeout(std::time::Duration::from_secs(25))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let details = DriverEngine::search_catalog(&client, &query).await?;
        return Ok(DriverEngine::to_file_groups(details));
    }

    let engine = SearchEngine::new();
    Ok(engine.search(&query, category.as_deref()).await)
}

#[tauri::command]
async fn search_with_status(query: String, category: Option<String>) -> Result<(Vec<FileGroup>, Vec<ProviderStatus>), String> {
    let engine = SearchEngine::new();
    Ok(engine.search_with_status(&query, category.as_deref()).await)
}

#[tauri::command]
async fn search_drivers(hardware_id: String) -> Result<Vec<DriverDetail>, String> {
    let client = reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
        )
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    DriverEngine::search_catalog(&client, &hardware_id).await
}

#[tauri::command]
fn get_system_devices() -> Result<Vec<DeviceItem>, String> {
    DeviceScanner::get_system_devices()
}

#[tauri::command]
async fn check_driver_updates(hardware_id: String) -> Result<Vec<DriverDetail>, String> {
    let client = reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
        )
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    DriverEngine::search_catalog(&client, &hardware_id).await
}

#[tauri::command]
async fn check_software_updates() -> Result<updates::UpdateCheckResult, String> {
    Ok(updates::check_software_updates().await)
}

#[tauri::command]
async fn get_software_inventory() -> Result<inventory::InventoryResult, String> {
    Ok(inventory::get_software_inventory().await)
}

#[tauri::command]
async fn resolve_download(url: String, source: String) -> Result<ResolvedArtifact, String> {
    resolver::resolve(&url, &source).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(DownloadManager::new())
        .setup(|app| {
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let db = Database::new(&app_handle).await;
                if let Ok(db) = db {
                    // Get active tasks before moving db into managed state
                    let active_tasks = db.get_active_download_tasks().await.ok().unwrap_or_default();
                    let active_torrents = db.get_active_torrent_tasks().await.ok().unwrap_or_default();
                    
                    app_handle.manage(db.clone());
                    
                    // Initialize torrent manager
                    let torrent_manager = TorrentManager::new(db.clone(), app_handle.clone()).await;
                    if let Ok(tm) = torrent_manager {
                        app_handle.manage(tm);
                    }
                    
                    // Restore active HTTP downloads on startup
                    let manager = app_handle.state::<DownloadManager>();
                    for task in active_tasks {
                        if let Some(artifact) = task.artifact.clone() {
                            let _ = downloader::start_download(
                                app_handle.clone(),
                                manager.clone(),
                                task.url,
                                task.title,
                                Some(std::path::PathBuf::from(&task.path).parent().unwrap().to_string_lossy().to_string()),
                                artifact,
                            ).await;
                        }
                    }
                    
                    // Restore active torrent tasks on startup
                    if let Some(tm) = app_handle.try_state::<std::sync::Arc<TorrentManager>>() {
                        for task in active_torrents {
                            if task.status == "downloading" || task.status == "seeding" || task.status == "paused" {
                                let _ = tm.start_torrent(task.magnet_url, task.save_dir).await;
                            }
                        }
                    }
                }
            });
            
            // Check for updates on startup
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(updater) = app_handle.updater() {
                    if let Err(e) = updater.check().await {
                        tracing::warn!("Updater check failed: {}", e);
                    }
                }
            });
            
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            search,
            search_with_status,
            search_drivers,
            get_system_devices,
            check_driver_updates,
            check_software_updates,
            get_software_inventory,
            resolve_download,
            downloader::start_download,
            downloader::pause_download,
            downloader::resume_download,
            downloader::cancel_download,
            downloader::retry_download,
            downloader::get_downloads,
            downloader::default_download_dir,
            downloader::set_download_dir,
            downloader::set_concurrency,
            db::db_get_downloads,
            db::db_get_search_history,
            db::db_clear_search_history,
            db::db_get_setting,
            db::db_set_setting,
            db::db_get_all_settings,
            db::read_file,
            db::write_file,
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