use crate::models::{DownloadTask, TorrentTask, AvCacheEntry, AvResult, AvEngine};
use chrono::{DateTime, Utc};
use sqlx::{migrate::MigrateDatabase, sqlite::{SqliteConnectOptions, SqlitePoolOptions}, Row, Sqlite, SqlitePool};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("Database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("Migration error: {0}")]
    Migration(String),
    #[error("Path error: {0}")]
    Path(String),
}

impl From<DbError> for String {
    fn from(err: DbError) -> Self {
        err.to_string()
    }
}

pub type DbResult<T> = Result<T, DbError>;

/// Database connection pool
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /// Initialize database connection and run migrations
    pub async fn new(app_handle: &AppHandle) -> DbResult<Self> {
        let db_path = Self::db_path(app_handle)?;
        
        // Ensure parent directory exists
        if let Some(parent) = db_path.parent() {
            tokio::fs::create_dir_all(parent).await
                .map_err(|e| DbError::Path(e.to_string()))?;
        }
        
        // Create database if it doesn't exist
        let db_url = format!("sqlite://{}", db_path.to_string_lossy());
        if !Sqlite::database_exists(&db_url).await.unwrap_or(false) {
            Sqlite::create_database(&db_url).await
                .map_err(|e| DbError::Migration(e.to_string()))?;
        }
        
        // Connect with WAL mode for better concurrency
        let options = SqliteConnectOptions::new()
            .filename(&db_path)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
            .create_if_missing(true)
            .foreign_keys(true);
        
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;
        
        // Run migrations
        Self::run_migrations(&pool).await?;
        
        Ok(Self { pool })
    }
    
    /// Get database file path in app data directory
    fn db_path(app_handle: &AppHandle) -> DbResult<PathBuf> {
        let app_dir = app_handle
            .path()
            .app_data_dir()
            .map_err(|e| DbError::Path(e.to_string()))?;
        
        Ok(app_dir.join("lumen.db"))
    }
    
    /// Run database migrations
    async fn run_migrations(pool: &SqlitePool) -> DbResult<()> {
        sqlx::migrate!("./migrations")
            .run(pool)
            .await
            .map_err(|e| DbError::Migration(e.to_string()))?;
        Ok(())
    }
    
    /// Get the underlying pool for direct queries
    #[allow(dead_code)]
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }
    
    // ===== Download Tasks =====
    
    /// Save or update a download task
    pub async fn save_download_task(&self, task: &DownloadTask) -> DbResult<()> {
        let artifact_json = task.artifact.as_ref()
            .map(|a| serde_json::to_string(a).unwrap_or_default())
            .unwrap_or_default();
        
        sqlx::query(
            r#"
            INSERT INTO download_tasks (id, title, url, total_bytes, downloaded_bytes, status, speed, path, error, progress, artifact, retry_count, driver_hardware_id, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                url = excluded.url,
                total_bytes = excluded.total_bytes,
                downloaded_bytes = excluded.downloaded_bytes,
                status = excluded.status,
                speed = excluded.speed,
                path = excluded.path,
                error = excluded.error,
                progress = excluded.progress,
                artifact = excluded.artifact,
                retry_count = excluded.retry_count,
                driver_hardware_id = excluded.driver_hardware_id,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(&task.id)
        .bind(&task.title)
        .bind(&task.url)
        .bind(task.total_bytes as i64)
        .bind(task.downloaded_bytes as i64)
        .bind(&task.status)
        .bind(task.speed)
        .bind(&task.path)
        .bind(&task.error)
        .bind(task.progress)
        .bind(&artifact_json)
        .bind(task.retry_count as i64)
        .bind(&task.driver_hardware_id)
        .bind(task.created_at.unwrap_or_else(|| Utc::now()))
        .bind(Utc::now())
        .execute(&self.pool)
        .await?;
        
        Ok(())
    }
    
    /// Get a download task by ID
    #[allow(dead_code)]
    pub async fn get_download_task(&self, id: &str) -> DbResult<Option<DownloadTask>> {
        let row = sqlx::query(
            "SELECT id, title, url, total_bytes, downloaded_bytes, status, speed, path, error, progress, artifact, retry_count, driver_hardware_id, created_at, completed_at FROM download_tasks WHERE id = ?"
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        
        Ok(row.map(self::row_to_download_task))
    }
    
    /// Get all download tasks
    pub async fn get_all_download_tasks(&self) -> DbResult<Vec<DownloadTask>> {
        let rows = sqlx::query(
            "SELECT id, title, url, total_bytes, downloaded_bytes, status, speed, path, error, progress, artifact, retry_count, driver_hardware_id, created_at, completed_at FROM download_tasks ORDER BY created_at DESC"
        )
        .fetch_all(&self.pool)
        .await?;
        
        Ok(rows.into_iter().map(self::row_to_download_task).collect())
    }
    
    /// Get queued and downloading tasks (for resuming on startup)
    pub async fn get_active_download_tasks(&self) -> DbResult<Vec<DownloadTask>> {
        let rows = sqlx::query(
            r#"
            SELECT id, title, url, total_bytes, downloaded_bytes, status, speed, path, error, progress, artifact, retry_count, driver_hardware_id, created_at, completed_at 
            FROM download_tasks 
            WHERE status IN ('queued', 'downloading', 'paused')
            ORDER BY created_at ASC
            "#
        )
        .fetch_all(&self.pool)
        .await?;
        
        Ok(rows.into_iter().map(self::row_to_download_task).collect())
    }
    
    /// Delete a download task
    #[allow(dead_code)]
    pub async fn delete_download_task(&self, id: &str) -> DbResult<()> {
        sqlx::query("DELETE FROM download_tasks WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    
    /// Update task status and progress
    pub async fn update_task_progress(&self, id: &str, downloaded: u64, total: u64, speed: f64, status: &str, progress: f64) -> DbResult<()> {
        sqlx::query(
            "UPDATE download_tasks SET downloaded_bytes = ?, total_bytes = ?, speed = ?, status = ?, progress = ?, updated_at = ? WHERE id = ?"
        )
        .bind(downloaded as i64)
        .bind(total as i64)
        .bind(speed)
        .bind(status)
        .bind(progress)
        .bind(Utc::now())
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    
    /// Mark task as completed
    pub async fn mark_task_completed(&self, id: &str) -> DbResult<()> {
        sqlx::query(
            "UPDATE download_tasks SET status = 'completed', progress = 100.0, speed = 0.0, completed_at = ?, updated_at = ? WHERE id = ?"
        )
        .bind(Utc::now())
        .bind(Utc::now())
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    
    /// Mark task as failed
    pub async fn mark_task_failed(&self, id: &str, error: &str) -> DbResult<()> {
        sqlx::query(
            "UPDATE download_tasks SET status = 'failed', error = ?, speed = 0.0, updated_at = ? WHERE id = ?"
        )
        .bind(error)
        .bind(Utc::now())
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Mark task as cancelled
    pub async fn mark_task_cancelled(&self, id: &str) -> DbResult<()> {
        sqlx::query(
            "UPDATE download_tasks SET status = 'cancelled', speed = 0.0, updated_at = ? WHERE id = ?"
        )
        .bind(Utc::now())
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    
    // ===== Search History =====
    
    /// Save search query to history
    #[allow(dead_code)]
    pub async fn save_search_history(&self, query: &str, category: Option<&str>, result_count: i64) -> DbResult<()> {
        sqlx::query(
            "INSERT INTO search_history (query, category, result_count, created_at) VALUES (?, ?, ?, ?)"
        )
        .bind(query)
        .bind(category)
        .bind(result_count)
        .bind(Utc::now())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    
    /// Get recent search history
    pub async fn get_search_history(&self, limit: i64) -> DbResult<Vec<SearchHistoryEntry>> {
        let rows = sqlx::query(
            "SELECT id, query, category, result_count, created_at FROM search_history ORDER BY created_at DESC LIMIT ?"
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        
        Ok(rows.into_iter().map(|row| SearchHistoryEntry {
            id: row.get("id"),
            query: row.get("query"),
            category: row.get("category"),
            result_count: row.get("result_count"),
            created_at: row.get("created_at"),
        }).collect())
    }
    
    /// Clear search history
    pub async fn clear_search_history(&self) -> DbResult<()> {
        sqlx::query("DELETE FROM search_history").execute(&self.pool).await?;
        Ok(())
    }
    
    // ===== Settings =====
    
    /// Get a setting value
    pub async fn get_setting(&self, key: &str) -> DbResult<Option<String>> {
        let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.get("value")))
    }
    
    /// Set a setting value
    pub async fn set_setting(&self, key: &str, value: &str) -> DbResult<()> {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value"
        )
        .bind(key)
        .bind(value)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    
    /// Get all settings
    pub async fn get_all_settings(&self) -> DbResult<Vec<Setting>> {
        let rows = sqlx::query("SELECT key, value FROM settings")
            .fetch_all(&self.pool)
            .await?;
        
        Ok(rows.into_iter().map(|row| Setting {
            key: row.get("key"),
            value: row.get("value"),
        }).collect())
    }
}

fn row_to_download_task(row: sqlx::sqlite::SqliteRow) -> DownloadTask {
    let artifact_json: Option<String> = row.get("artifact");
    let artifact = artifact_json
        .filter(|json| !json.is_empty())
        .and_then(|json| serde_json::from_str(&json).ok());

    DownloadTask {
        id: row.get("id"),
        title: row.get("title"),
        url: row.get("url"),
        total_bytes: row.get::<i64, _>("total_bytes") as u64,
        downloaded_bytes: row.get::<i64, _>("downloaded_bytes") as u64,
        status: row.get("status"),
        speed: row.get("speed"),
        path: row.get("path"),
        error: row.get("error"),
        progress: row.get("progress"),
        artifact,
        retry_count: row.get::<i64, _>("retry_count") as u32,
        driver_hardware_id: row.get("driver_hardware_id"),
        created_at: row.get("created_at"),
        completed_at: row.get("completed_at"),
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct SearchHistoryEntry {
    pub id: i64,
    pub query: String,
    pub category: Option<String>,
    pub result_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Setting {
    pub key: String,
    pub value: String,
}

// Tauri commands
#[tauri::command]
pub async fn db_get_downloads(app: tauri::AppHandle) -> Result<Vec<DownloadTask>, String> {
    let db = get_db(&app).await?;
    db.get_all_download_tasks().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn db_get_search_history(app: tauri::AppHandle, limit: Option<i64>) -> Result<Vec<SearchHistoryEntry>, String> {
    let db = get_db(&app).await?;
    db.get_search_history(limit.unwrap_or(50)).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn db_clear_search_history(app: tauri::AppHandle) -> Result<(), String> {
    let db = get_db(&app).await?;
    db.clear_search_history().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn db_get_setting(app: tauri::AppHandle, key: String) -> Result<Option<String>, String> {
    let db = get_db(&app).await?;
    db.get_setting(&key).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn db_set_setting(app: tauri::AppHandle, key: String, value: String) -> Result<(), String> {
    let db = get_db(&app).await?;
    db.set_setting(&key, &value).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn db_get_all_settings(app: tauri::AppHandle) -> Result<std::collections::HashMap<String, String>, String> {
    let db = get_db(&app).await?;
    let settings = db.get_all_settings().await.map_err(|e| e.to_string())?;
    Ok(settings.into_iter().map(|s| (s.key, s.value)).collect())
}

#[tauri::command]
pub async fn read_file(_app: tauri::AppHandle, path: String) -> Result<String, String> {
    tokio::fs::read_to_string(&path).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn write_file(_app: tauri::AppHandle, path: String, content: String) -> Result<(), String> {
    tokio::fs::write(&path, content).await.map_err(|e| e.to_string())
}

// Helper to get database from app state
async fn get_db(app: &tauri::AppHandle) -> DbResult<Database> {
    app.try_state::<Database>()
        .ok_or(DbError::Path("Database not initialized".into()))
        .map(|state| state.inner().clone())
}

// ===== Antivirus Cache =====

impl Database {
    /// Get AV cache entry by SHA256
    pub async fn get_av_cache(&self, sha256: &str) -> DbResult<Option<AvCacheEntry>> {
        let row = sqlx::query(
            "SELECT sha256, result, threat_name, engine, scanned_at, file_size FROM av_cache WHERE sha256 = ?"
        )
        .bind(sha256)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|row| {
            let result_str: String = row.get("result");
            let engine_str: String = row.get("engine");
            AvCacheEntry {
                sha256: row.get("sha256"),
                result: AvResult::from_str(&result_str),
                threat_name: row.get("threat_name"),
                engine: AvEngine::from_str(&engine_str),
                scanned_at: row.get("scanned_at"),
                file_size: row.get("file_size"),
            }
        }))
    }

    /// Save AV cache entry
    pub async fn save_av_cache(&self, entry: &AvCacheEntry) -> DbResult<()> {
        sqlx::query(
            r#"
            INSERT INTO av_cache (sha256, result, threat_name, engine, scanned_at, file_size)
            VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT(sha256) DO UPDATE SET
                result = excluded.result,
                threat_name = excluded.threat_name,
                engine = excluded.engine,
                scanned_at = excluded.scanned_at,
                file_size = excluded.file_size
            "#,
        )
        .bind(&entry.sha256)
        .bind(entry.result.as_str())
        .bind(&entry.threat_name)
        .bind(entry.engine.as_str())
        .bind(entry.scanned_at)
        .bind(entry.file_size)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Get AV cache stats
    pub async fn get_av_cache_stats(&self) -> DbResult<serde_json::Value> {
        let row = sqlx::query(
            "SELECT COUNT(*) as count, engine FROM av_cache GROUP BY engine"
        )
        .fetch_all(&self.pool)
        .await?;

        let mut stats = serde_json::Map::new();
        for r in row {
            let engine: String = r.get("engine");
            let count: i64 = r.get("count");
            stats.insert(engine, serde_json::Value::Number(count.into()));
        }
        Ok(serde_json::Value::Object(stats))
    }

    /// Clear AV cache
    pub async fn clear_av_cache(&self) -> DbResult<()> {
        sqlx::query("DELETE FROM av_cache").execute(&self.pool).await?;
        Ok(())
    }

    // ===== Torrent Tasks =====

    /// Save or update a torrent task
    pub async fn save_torrent_task(&self, task: &TorrentTask) -> DbResult<()> {
        sqlx::query(
            r#"
            INSERT INTO torrent_tasks (id, info_hash, magnet_url, name, total_size, downloaded_bytes, uploaded_bytes, status, error, save_dir, files_json, trackers_json, selected_files_json, peers_connected, peers_total, download_speed, upload_speed, progress, created_at, started_at, completed_at, av_status, av_threat_name, av_scanned_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                info_hash = excluded.info_hash,
                magnet_url = excluded.magnet_url,
                name = excluded.name,
                total_size = excluded.total_size,
                downloaded_bytes = excluded.downloaded_bytes,
                uploaded_bytes = excluded.uploaded_bytes,
                status = excluded.status,
                error = excluded.error,
                save_dir = excluded.save_dir,
                files_json = excluded.files_json,
                trackers_json = excluded.trackers_json,
                selected_files_json = excluded.selected_files_json,
                peers_connected = excluded.peers_connected,
                peers_total = excluded.peers_total,
                download_speed = excluded.download_speed,
                upload_speed = excluded.upload_speed,
                progress = excluded.progress,
                started_at = excluded.started_at,
                completed_at = excluded.completed_at,
                av_status = excluded.av_status,
                av_threat_name = excluded.av_threat_name,
                av_scanned_at = excluded.av_scanned_at
            "#,
        )
        .bind(&task.id)
        .bind(&task.info_hash)
        .bind(&task.magnet_url)
        .bind(&task.name)
        .bind(task.total_size as i64)
        .bind(task.downloaded_bytes as i64)
        .bind(task.uploaded_bytes as i64)
        .bind(&task.status)
        .bind(&task.error)
        .bind(&task.save_dir)
        .bind(&task.files_json)
        .bind(&task.trackers_json)
        .bind(&task.selected_files_json)
        .bind(task.peers_connected as i64)
        .bind(task.peers_total as i64)
        .bind(task.download_speed as i64)
        .bind(task.upload_speed as i64)
        .bind(task.progress)
        .bind(task.created_at)
        .bind(task.started_at)
        .bind(task.completed_at)
        .bind(&task.av_status)
        .bind(&task.av_threat_name)
        .bind(task.av_scanned_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Get a torrent task by ID
    #[allow(dead_code)]
    pub async fn get_torrent_task(&self, id: &str) -> DbResult<Option<TorrentTask>> {
        let row = sqlx::query(
            "SELECT * FROM torrent_tasks WHERE id = ?"
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(self::row_to_torrent_task))
    }

    /// Get all torrent tasks
    pub async fn get_all_torrent_tasks(&self) -> DbResult<Vec<TorrentTask>> {
        let rows = sqlx::query(
            "SELECT * FROM torrent_tasks ORDER BY created_at DESC"
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(self::row_to_torrent_task).collect())
    }

    /// Get active torrent tasks (for resuming on startup)
    pub async fn get_active_torrent_tasks(&self) -> DbResult<Vec<TorrentTask>> {
        let rows = sqlx::query(
            r#"
            SELECT * FROM torrent_tasks 
            WHERE status IN ('queued', 'downloading', 'seeding', 'paused')
            ORDER BY created_at ASC
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(self::row_to_torrent_task).collect())
    }

    /// Delete a torrent task
    pub async fn delete_torrent_task(&self, id: &str) -> DbResult<()> {
        sqlx::query("DELETE FROM torrent_tasks WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

fn row_to_torrent_task(row: sqlx::sqlite::SqliteRow) -> TorrentTask {
    TorrentTask {
        id: row.get("id"),
        info_hash: row.get("info_hash"),
        magnet_url: row.get("magnet_url"),
        name: row.get("name"),
        total_size: row.get::<i64, _>("total_size") as u64,
        downloaded_bytes: row.get::<i64, _>("downloaded_bytes") as u64,
        uploaded_bytes: row.get::<i64, _>("uploaded_bytes") as u64,
        status: row.get("status"),
        error: row.get("error"),
        save_dir: row.get("save_dir"),
        files_json: row.get("files_json"),
        trackers_json: row.get("trackers_json"),
        selected_files_json: row.get("selected_files_json"),
        peers_connected: row.get::<i64, _>("peers_connected") as u32,
        peers_total: row.get::<i64, _>("peers_total") as u32,
        download_speed: row.get::<i64, _>("download_speed") as u64,
        upload_speed: row.get::<i64, _>("upload_speed") as u64,
        progress: row.get("progress"),
        created_at: row.get("created_at"),
        started_at: row.get("started_at"),
        completed_at: row.get("completed_at"),
        av_status: row.get("av_status"),
        av_threat_name: row.get("av_threat_name"),
        av_scanned_at: row.get("av_scanned_at"),
    }
}

impl Clone for Database {
    fn clone(&self) -> Self {
        Self { pool: self.pool.clone() }
    }
}