use crate::db::Database;
use crate::models::{TorrentFile, TorrentTask};
use librqbit::{
    AddTorrent, AddTorrentOptions, Api, ManagedTorrent, Magnet, Session, SessionOptions,
    TorrentStatsState,
};
use librqbit::api::TorrentIdOrHash;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::RwLock;
use tokio::time::interval;
use tracing::{error, info, warn};

type Handle = Arc<ManagedTorrent>;

pub struct TorrentManager {
    session: Arc<Session>,
    api: Api,
    db: Database,
    app: AppHandle,
    tasks: Arc<RwLock<HashMap<String, TorrentTaskState>>>,
}

struct TorrentTaskState {
    task: TorrentTask,
    torrent_id: usize,
    handle: Handle,
}

impl TorrentManager {
    pub async fn new(db: Database, app: AppHandle) -> Result<Arc<Self>, String> {
        let download_dir = dirs::download_dir()
            .unwrap_or_else(|| dirs::home_dir().unwrap())
            .join("Lumen");

        let session = Session::new_with_opts(download_dir, SessionOptions::default())
            .await
            .map_err(|e| format!("Failed to create torrent session: {e}"))?;

        let api = Api::new(session.clone(), None);

        let tasks = Arc::new(RwLock::new(HashMap::new()));

        let manager = Arc::new(Self {
            session,
            api,
            db,
            app,
            tasks,
        });

        manager.spawn_event_loop();
        Ok(manager)
    }

    /// Spawn the background event loop.
    fn spawn_event_loop(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            me.event_loop().await;
        });
    }

    async fn event_loop(&self) {
        let mut tick = interval(Duration::from_secs(2));
        loop {
            tick.tick().await;

            let task_ids: Vec<String> = {
                let tasks = self.tasks.read().await;
                tasks.keys().cloned().collect()
            };

            for task_id in task_ids {
                let (handle, mut updated_task) = {
                    let tasks = self.tasks.read().await;
                    match tasks.get(&task_id) {
                        Some(state) => (state.handle.clone(), state.task.clone()),
                        None => continue,
                    }
                };

                let stats = handle.stats();
                let total = stats.total_bytes;
                let progress_bytes = stats.progress_bytes;

                updated_task.downloaded_bytes = progress_bytes;
                updated_task.uploaded_bytes = stats.uploaded_bytes;
                updated_task.total_size = total;
                updated_task.progress = if total > 0 {
                    progress_bytes as f64 / total as f64 * 100.0
                } else {
                    0.0
                };

                if let Some(name) = handle.name() {
                    updated_task.name = name;
                }

                let mut peers_connected = 0u32;
                let mut peers_total = 0u32;
                let (mut down_speed, mut up_speed) = (0u64, 0u64);
                if let Some(live) = stats.live.as_ref() {
                    down_speed = live.download_speed.as_bytes();
                    up_speed = live.upload_speed.as_bytes();
                    peers_connected = live.snapshot.peer_stats.live;
                    peers_total = live.snapshot.peer_stats.seen;
                }
                updated_task.download_speed = down_speed;
                updated_task.upload_speed = up_speed;
                updated_task.peers_connected = peers_connected;
                updated_task.peers_total = peers_total;

                // Refresh file list once metadata is resolved.
                if total > 0 && (updated_task.files_json == "[]" || updated_task.total_size == 0) {
                    if let Some((files_json, trackers_json)) =
                        self.torrent_file_metadata(handle.as_ref())
                    {
                        updated_task.files_json = files_json;
                        if updated_task.trackers_json == "[]" {
                            updated_task.trackers_json = trackers_json;
                        }
                    }
                }

                let mut completed_now = false;
                match stats.state {
                    TorrentStatsState::Initializing { paused } => {
                        updated_task.status = if paused { "paused" } else { "queued" }.into();
                    }
                    TorrentStatsState::Live => {
                        if stats.finished {
                            if updated_task.status != "completed" && updated_task.status != "seeding" {
                                completed_now = true;
                            }
                            updated_task.status = "seeding".into();
                            updated_task.progress = 100.0;
                            if updated_task.completed_at.is_none() {
                                updated_task.completed_at = Some(chrono::Utc::now());
                            }
                        } else {
                            updated_task.status = "downloading".into();
                            if updated_task.started_at.is_none() {
                                updated_task.started_at = Some(chrono::Utc::now());
                            }
                        }
                    }
                    TorrentStatsState::Paused => {
                        updated_task.status = "paused".into();
                    }
                    TorrentStatsState::Error => {
                        updated_task.status = "failed".into();
                        updated_task.error = stats.error.clone();
                    }
                }

                if !updated_task.av_status.eq_ignore_ascii_case("clean")
                    && updated_task.av_status != "threat"
                {
                    if completed_now {
                        updated_task.av_status = "scanning".into();
                    }
                }

                // Persist and update in-memory state.
                {
                    let mut tasks = self.tasks.write().await;
                    if let Some(state) = tasks.get_mut(&task_id) {
                        state.task = updated_task.clone();
                    }
                }
                if let Err(e) = self.db.save_torrent_task(&updated_task).await {
                    error!("Failed to save torrent task {}: {}", task_id, e);
                }

                let _ = self.app.emit("torrent-progress", &updated_task);

                if completed_now {
                    self.trigger_av_scan(updated_task).await;
                }
            }
        }
    }

    fn torrent_file_metadata(&self, handle: &ManagedTorrent) -> Option<(String, String)> {
        let id = handle.id();
        let details = self.api.api_torrent_details(TorrentIdOrHash::Id(id)).ok()?;
        let files = details.files?;
        let selected: Vec<usize> = handle.only_files().unwrap_or_default();
        let file_infos: Vec<TorrentFile> = files
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let path = if f.components.is_empty() {
                    f.name.clone()
                } else {
                    f.components.join("/")
                };
                TorrentFile {
                    index: i,
                    path,
                    length: f.length,
                    priority: if f.included || selected.is_empty() || selected.contains(&i) {
                        1
                    } else {
                        0
                    },
                    progress: 0.0,
                }
            })
            .collect();
        let files_json = serde_json::to_string(&file_infos).ok()?;
        let trackers_json = serde_json::to_string(&Vec::<String>::new()).ok()?;
        Some((files_json, trackers_json))
    }

    async fn trigger_av_scan(&self, task: TorrentTask) {
        let save_dir = PathBuf::from(&task.save_dir);
        let files: Vec<TorrentFile> = serde_json::from_str(&task.files_json).unwrap_or_default();

        let mut final_status = "clean".to_string();
        let mut final_threat: Option<String> = None;
        let mut scanned_any = false;

        for file in files.iter().filter(|f| f.priority > 0) {
            let file_path = save_dir.join(&file.path);
            if !file_path.exists() {
                continue;
            }
            let scanner = crate::antivirus::AntivirusScanner::new(self.db.clone());
            let result = scanner.scan_file(&file_path).await;
            scanned_any = true;
            match result.result {
                crate::models::AvResult::Clean => {}
                crate::models::AvResult::Threat => {
                    final_status = "threat".into();
                    final_threat = result.threat_name;
                    break;
                }
                crate::models::AvResult::Unavailable => {
                    if final_status == "clean" {
                        final_status = "unavailable".into();
                    }
                }
                crate::models::AvResult::Error => {
                    if final_status == "clean" {
                        final_status = "error".into();
                    }
                }
            }
        }

        if !scanned_any {
            final_status = "unavailable".into();
        }

        let mut updated = task;
        updated.av_status = final_status;
        updated.av_threat_name = final_threat;
        updated.av_scanned_at = Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0),
        );

        {
            let mut tasks = self.tasks.write().await;
            if let Some(state) = tasks.get_mut(&updated.id) {
                state.task = updated.clone();
            }
        }
        let _ = self.db.save_torrent_task(&updated).await;
        let _ = self.app.emit("torrent-progress", &updated);
    }

    pub async fn start_torrent(&self, magnet_url: String, save_dir: String) -> Result<String, String> {
        let output_folder = PathBuf::from(&save_dir);
        tokio::fs::create_dir_all(&output_folder)
            .await
            .map_err(|e| e.to_string())?;

        let magnet = Magnet::parse(&magnet_url).ok();
        let trackers: Vec<String> = magnet
            .as_ref()
            .map(|m| m.trackers.clone())
            .unwrap_or_default();
        let name_hint = magnet
            .as_ref()
            .and_then(|m| m.name.clone())
            .unwrap_or_else(|| "Unknown torrent".to_string());

        let opts = AddTorrentOptions {
            output_folder: Some(save_dir.clone()),
            overwrite: true,
            ..Default::default()
        };

        let response = self
            .session
            .add_torrent(AddTorrent::from_url(magnet_url.clone()), Some(opts))
            .await
            .map_err(|e| format!("Failed to add torrent: {e}"))?;

        let handle = response
            .into_handle()
            .ok_or_else(|| "Torrent was not added (list-only response)".to_string())?;

        let torrent_id = handle.id();
        let info_hash = handle.info_hash().as_string();
        let name = handle.name().unwrap_or(name_hint);

        let (files_json, _) = self
            .torrent_file_metadata(handle.as_ref())
            .unwrap_or_else(|| ("[]".to_string(), "[]".to_string()));

        let selected_files: Vec<usize> = handle.only_files().unwrap_or_default();
        let selected_files_json = serde_json::to_string(&selected_files).unwrap_or_else(|_| "[]".into());
        let trackers_json = serde_json::to_string(&trackers).unwrap_or_else(|_| "[]".into());

        let task = TorrentTask {
            id: uuid::Uuid::new_v4().to_string(),
            info_hash,
            magnet_url,
            name: name.clone(),
            total_size: handle.stats().total_bytes,
            downloaded_bytes: 0,
            uploaded_bytes: 0,
            status: "queued".to_string(),
            error: None,
            save_dir,
            files_json,
            trackers_json,
            selected_files_json,
            peers_connected: 0,
            peers_total: 0,
            download_speed: 0,
            upload_speed: 0,
            progress: 0.0,
            created_at: chrono::Utc::now(),
            started_at: None,
            completed_at: None,
            av_status: "pending".to_string(),
            av_threat_name: None,
            av_scanned_at: None,
        };

        self.db
            .save_torrent_task(&task)
            .await
            .map_err(|e| e.to_string())?;

        let task_id = task.id.clone();
        self.tasks.write().await.insert(
            task_id.clone(),
            TorrentTaskState {
                task,
                torrent_id,
                handle,
            },
        );

        info!("Started torrent: {}", name);
        Ok(task_id)
    }

    pub async fn pause_torrent(&self, task_id: &str) -> Result<(), String> {
        let handle = {
            let tasks = self.tasks.read().await;
            tasks.get(task_id).map(|s| s.handle.clone())
        };
        let Some(handle) = handle else {
            return Err("Torrent task not found".into());
        };
        self.session
            .pause(&handle)
            .await
            .map_err(|e| e.to_string())?;
        self.set_status(task_id, "paused").await;
        Ok(())
    }

    pub async fn resume_torrent(&self, task_id: &str) -> Result<(), String> {
        let handle = {
            let tasks = self.tasks.read().await;
            tasks.get(task_id).map(|s| s.handle.clone())
        };
        let Some(handle) = handle else {
            return Err("Torrent task not found".into());
        };
        self.session
            .unpause(&handle)
            .await
            .map_err(|e| e.to_string())?;
        self.set_status(task_id, "downloading").await;
        Ok(())
    }

    async fn set_status(&self, task_id: &str, status: &str) {
        let task = {
            let mut tasks = self.tasks.write().await;
            match tasks.get_mut(task_id) {
                Some(state) => {
                    state.task.status = status.to_string();
                    Some(state.task.clone())
                }
                None => None,
            }
        };
        if let Some(task) = task {
            let _ = self.db.save_torrent_task(&task).await;
        }
    }

    pub async fn cancel_torrent(&self, task_id: &str, delete_files: bool) -> Result<(), String> {
        let state = self.tasks.write().await.remove(task_id);
        let Some(state) = state else {
            return Err("Torrent task not found".into());
        };
        if let Err(e) = self
            .session
            .delete(TorrentIdOrHash::Id(state.torrent_id), delete_files)
            .await
        {
            warn!("Failed to delete torrent from session: {}", e);
        }
        self.db
            .delete_torrent_task(task_id)
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// File priority: librqbit only supports include/exclude, and only at add time.
    /// We persist the selection so it is honoured on the next start.
    pub async fn set_file_priority(
        &self,
        task_id: &str,
        file_index: usize,
        priority: u8,
    ) -> Result<(), String> {
        let task = {
            let mut tasks = self.tasks.write().await;
            let Some(state) = tasks.get_mut(task_id) else {
                return Err("Torrent task not found".into());
            };
            let mut selected: Vec<usize> =
                serde_json::from_str(&state.task.selected_files_json).unwrap_or_default();
            if priority > 0 {
                if !selected.contains(&file_index) {
                    selected.push(file_index);
                }
            } else {
                selected.retain(|&i| i != file_index);
            }
            state.task.selected_files_json =
                serde_json::to_string(&selected).unwrap_or_else(|_| "[]".into());

            if let Ok(mut files) = serde_json::from_str::<Vec<TorrentFile>>(&state.task.files_json) {
                if let Some(f) = files.iter_mut().find(|f| f.index == file_index) {
                    f.priority = priority;
                }
                state.task.files_json =
                    serde_json::to_string(&files).unwrap_or_else(|_| "[]".into());
            }
            state.task.clone()
        };
        self.db
            .save_torrent_task(&task)
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn get_torrent_details(&self, task_id: &str) -> Result<TorrentDetails, String> {
        let (handle, task) = {
            let tasks = self.tasks.read().await;
            match tasks.get(task_id) {
                Some(state) => (state.handle.clone(), state.task.clone()),
                None => return Err("Torrent task not found".into()),
            }
        };

        let stats = handle.stats();
        let total = stats.total_bytes;
        let progress = if total > 0 {
            stats.progress_bytes as f64 / total as f64 * 100.0
        } else {
            task.progress
        };

        let mut down_speed = 0u64;
        let mut up_speed = 0u64;
        let mut peers_connected = 0u32;
        let mut peers_total = 0u32;
        if let Some(live) = stats.live.as_ref() {
            down_speed = live.download_speed.as_bytes();
            up_speed = live.upload_speed.as_bytes();
            peers_connected = live.snapshot.peer_stats.live;
            peers_total = live.snapshot.peer_stats.seen;
        }

        let details = self
            .api
            .api_torrent_details(TorrentIdOrHash::Id(handle.id()))
            .map_err(|e| format!("Failed to get torrent details: {e}"))?;

        let selected: Vec<usize> = handle.only_files().unwrap_or_default();
        let mut file_details = Vec::new();
        if let Some(files) = details.files.as_ref() {
            for (i, f) in files.iter().enumerate() {
                let path = if f.components.is_empty() {
                    f.name.clone()
                } else {
                    f.components.join("/")
                };
                let have = stats.file_progress.get(i).copied().unwrap_or(0);
                let file_progress = if f.length > 0 {
                    have as f64 / f.length as f64
                } else {
                    0.0
                };
                let included = f.included || selected.is_empty() || selected.contains(&i);
                file_details.push(TorrentFileDetail {
                    index: i,
                    path,
                    length: f.length,
                    priority: if included { 1 } else { 0 },
                    progress: file_progress.clamp(0.0, 1.0),
                });
            }
        }

        let trackers: Vec<String> =
            serde_json::from_str(&task.trackers_json).unwrap_or_default();

        Ok(TorrentDetails {
            task_id: task_id.to_string(),
            name: handle.name().unwrap_or(task.name),
            info_hash: task.info_hash,
            total_size: total,
            downloaded: stats.progress_bytes,
            uploaded: stats.uploaded_bytes,
            progress,
            status: task.status,
            download_speed: down_speed,
            upload_speed: up_speed,
            peers_connected,
            peers_total,
            files: file_details,
            peers: Vec::new(),
            trackers,
            av_status: task.av_status,
            av_threat_name: task.av_threat_name,
        })
    }
}

#[derive(Debug, serde::Serialize)]
pub struct TorrentDetails {
    pub task_id: String,
    pub name: String,
    pub info_hash: String,
    pub total_size: u64,
    pub downloaded: u64,
    pub uploaded: u64,
    pub progress: f64,
    pub status: String,
    pub download_speed: u64,
    pub upload_speed: u64,
    pub peers_connected: u32,
    pub peers_total: u32,
    pub files: Vec<TorrentFileDetail>,
    pub peers: Vec<PeerDetail>,
    pub trackers: Vec<String>,
    pub av_status: String,
    pub av_threat_name: Option<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct TorrentFileDetail {
    pub index: usize,
    pub path: String,
    pub length: u64,
    pub priority: u8,
    pub progress: f64,
}

#[derive(Debug, serde::Serialize)]
pub struct PeerDetail {
    pub ip: String,
    pub client: String,
    pub progress: f64,
    pub download_speed: u64,
    pub upload_speed: u64,
    pub flags: String,
}

// Tauri commands
#[tauri::command]
pub async fn torrent_start(
    magnet_url: String,
    save_dir: Option<String>,
    manager: tauri::State<'_, Arc<TorrentManager>>,
) -> Result<String, String> {
    let save_dir = save_dir.unwrap_or_else(|| {
        dirs::download_dir()
            .unwrap_or_else(|| dirs::home_dir().unwrap())
            .to_string_lossy()
            .to_string()
    });
    manager.start_torrent(magnet_url, save_dir).await
}

#[tauri::command]
pub async fn torrent_pause(
    task_id: String,
    manager: tauri::State<'_, Arc<TorrentManager>>,
) -> Result<(), String> {
    manager.pause_torrent(&task_id).await
}

#[tauri::command]
pub async fn torrent_resume(
    task_id: String,
    manager: tauri::State<'_, Arc<TorrentManager>>,
) -> Result<(), String> {
    manager.resume_torrent(&task_id).await
}

#[tauri::command]
pub async fn torrent_cancel(
    task_id: String,
    delete_files: Option<bool>,
    manager: tauri::State<'_, Arc<TorrentManager>>,
) -> Result<(), String> {
    manager
        .cancel_torrent(&task_id, delete_files.unwrap_or(false))
        .await
}

#[tauri::command]
pub async fn torrent_set_priority(
    task_id: String,
    file_index: usize,
    priority: u8,
    manager: tauri::State<'_, Arc<TorrentManager>>,
) -> Result<(), String> {
    manager
        .set_file_priority(&task_id, file_index, priority)
        .await
}

#[tauri::command]
pub async fn torrent_details(
    task_id: String,
    manager: tauri::State<'_, Arc<TorrentManager>>,
) -> Result<TorrentDetails, String> {
    manager.get_torrent_details(&task_id).await
}

#[tauri::command]
pub async fn get_torrents(
    manager: tauri::State<'_, Arc<TorrentManager>>,
) -> Result<Vec<TorrentTask>, String> {
    manager
        .db
        .get_all_torrent_tasks()
        .await
        .map_err(|e| e.to_string())
}
