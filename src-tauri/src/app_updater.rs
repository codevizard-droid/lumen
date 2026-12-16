use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, ipc::Channel};
use tauri_plugin_updater::UpdaterExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LumenUpdateInfo {
    pub current_version: String,
    pub version: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", content = "data")]
pub enum UpdateDownloadEvent {
    #[serde(rename_all = "camelCase")]
    Started { content_length: Option<u64> },
    #[serde(rename_all = "camelCase")]
    Progress { chunk_length: usize },
    Finished,
}

#[tauri::command]
pub fn get_lumen_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
pub async fn check_lumen_update(app: AppHandle) -> Result<Option<LumenUpdateInfo>, String> {
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    let update = updater.check().await.map_err(|e| e.to_string())?;

    Ok(update.map(|u| LumenUpdateInfo {
        current_version: u.current_version,
        version: u.version,
        notes: u.body,
    }))
}

#[tauri::command]
pub async fn install_lumen_update(
    app: AppHandle,
    on_event: Channel<UpdateDownloadEvent>,
) -> Result<(), String> {
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(20 * 60))
        .build()
        .map_err(|e| e.to_string())?;

    let update = updater
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Lumen is already up to date".to_string())?;

    let progress_channel = on_event.clone();
    let finish_channel = on_event;
    let mut started = false;

    update
        .download_and_install(
            move |chunk_length, content_length| {
                if !started {
                    started = true;
                    let _ = progress_channel
                        .send(UpdateDownloadEvent::Started { content_length });
                }
                let _ = progress_channel.send(UpdateDownloadEvent::Progress { chunk_length });
            },
            move || {
                let _ = finish_channel.send(UpdateDownloadEvent::Finished);
            },
        )
        .await
        .map_err(|e| e.to_string())?;

    #[cfg(not(windows))]
    return app.restart();

    #[cfg(windows)]
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_download_events_match_frontend_contract() {
        let started = serde_json::to_value(UpdateDownloadEvent::Started {
            content_length: Some(1024),
        })
        .unwrap();
        assert_eq!(
            started,
            serde_json::json!({
                "event": "Started",
                "data": { "contentLength": 1024 }
            })
        );

        let progress = serde_json::to_value(UpdateDownloadEvent::Progress { chunk_length: 128 })
            .unwrap();
        assert_eq!(
            progress,
            serde_json::json!({
                "event": "Progress",
                "data": { "chunkLength": 128 }
            })
        );

        let finished = serde_json::to_value(UpdateDownloadEvent::Finished).unwrap();
        assert_eq!(finished, serde_json::json!({ "event": "Finished" }));
    }

    #[test]
    fn version_matches_crate_version() {
        assert_eq!(get_lumen_version(), env!("CARGO_PKG_VERSION"));
        assert_eq!(get_lumen_version(), "0.1.6");
    }
}
