mod antivirus;
mod app_updater;
mod db;
mod device;
mod downloader;
mod installer;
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
use downloader::DownloadManager;
use models::{FileGroup, ProviderStatus, ResolvedArtifact};
use device::{DeviceItem, PlatformInfo};
use search::driver::{self, DriverDetail};
use search::SearchEngine;
use tauri::Manager;
use torrent::{TorrentManager, torrent_start, torrent_pause, torrent_resume, torrent_cancel, torrent_set_priority, torrent_details, get_torrents};

#[tauri::command]
async fn search(query: String, category: Option<String>) -> Result<Vec<FileGroup>, String> {
    if category.as_deref() == Some("driver") {
        let client = driver::client();
        let details = driver::search(&client, &query).await?;
        return Ok(driver::to_file_groups(details));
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
    let client = driver::client();
    driver::search(&client, &hardware_id).await
}

#[tauri::command]
async fn prepare_driver_install(
    manager: tauri::State<'_, DownloadManager>,
    hardware_id: String,
) -> Result<installer::InstallPlan, String> {
    installer::prepare(manager.inner(), &hardware_id).await
}

#[tauri::command]
async fn install_driver(
    app: tauri::AppHandle,
    manager: tauri::State<'_, DownloadManager>,
    hardware_id: String,
    expected_url: String,
) -> Result<installer::InstallOutcome, String> {
    installer::install(app, manager.inner(), &hardware_id, &expected_url).await
}

#[tauri::command]
fn get_system_devices() -> Result<Vec<DeviceItem>, String> {
    Ok(device::enumerate())
}

#[tauri::command]
fn get_platform_info() -> PlatformInfo {
    device::platform_info()
}

#[tauri::command]
async fn check_driver_updates(hardware_id: String) -> Result<Vec<DriverDetail>, String> {
    let client = driver::client();
    driver::search(&client, &hardware_id).await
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
        .plugin(tauri_plugin_dialog::init())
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
                    let manager = app_handle.state::<DownloadManager>().inner().clone();
                    for task in active_tasks {
                        downloader::restore_task(&app_handle, &manager, task).await;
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
            downloader::start_download,
            downloader::pause_download,
            downloader::resume_download,
            downloader::cancel_download,
            downloader::delete_download,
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