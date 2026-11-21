mod downloader;
mod models;
mod ranking;
mod resolver;
mod search;
mod security;

use downloader::DownloadManager;
use models::SearchResult;
use search::SearchEngine;

#[tauri::command]
async fn search(query: String, category: Option<String>) -> Result<Vec<SearchResult>, String> {
    let engine = SearchEngine::new();
    Ok(engine.search(&query, category.as_deref()).await)
}

#[tauri::command]
async fn resolve_download(url: String, source: String) -> Result<String, String> {
    resolver::resolve(&url, &source).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(DownloadManager::new())
        .invoke_handler(tauri::generate_handler![
            search,
            resolve_download,
            downloader::start_download,
            downloader::pause_download,
            downloader::resume_download,
            downloader::cancel_download,
            downloader::get_downloads,
            downloader::default_download_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
