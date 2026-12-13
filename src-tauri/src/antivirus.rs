use crate::db::Database;
use crate::models::{AvCacheEntry, AvEngine, AvResult};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
#[cfg(target_os = "linux")]
use tokio::process::Command;
#[cfg(target_os = "linux")]
use tracing::debug;
use tracing::warn;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvEngineType {
    Defender,
    ClamAv,
    ClamAvSlow,
}

impl From<AvEngineType> for AvEngine {
    fn from(e: AvEngineType) -> Self {
        match e {
            AvEngineType::Defender => AvEngine::Defender,
            AvEngineType::ClamAv => AvEngine::ClamAv,
            AvEngineType::ClamAvSlow => AvEngine::ClamAvSlow,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ScanResult {
    pub result: AvResult,
    pub threat_name: Option<String>,
    pub engine: AvEngine,
}

pub struct AntivirusScanner {
    db: Database,
}

impl AntivirusScanner {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Compute SHA256 of a file
    async fn compute_sha256(path: &Path) -> Result<String, String> {
        use tokio::fs::File;
        use tokio::io::AsyncReadExt;

        let mut file = File::open(path).await.map_err(|e| e.to_string())?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 8192];

        loop {
            let n = file.read(&mut buffer).await.map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
        }

        Ok(hex::encode(hasher.finalize()))
    }

    /// Get file size
    async fn file_size(path: &Path) -> Result<u64, String> {
        let meta = tokio::fs::metadata(path).await.map_err(|e| e.to_string())?;
        Ok(meta.len())
    }

    /// Check cache first
    async fn check_cache(&self, sha256: &str) -> Option<AvCacheEntry> {
        self.db.get_av_cache(sha256).await.ok().flatten()
    }

    /// Save to cache
    async fn save_cache(&self, entry: &AvCacheEntry) -> Result<(), String> {
        self.db
            .save_av_cache(entry)
            .await
            .map_err(|e| e.to_string())
    }

    /// Scan a file, using cache if available
    pub async fn scan_file(&self, path: &Path) -> ScanResult {
        let sha256 = match Self::compute_sha256(path).await {
            Ok(h) => h,
            Err(e) => {
                warn!("Failed to compute SHA256: {}", e);
                return ScanResult {
                    result: AvResult::Error,
                    threat_name: None,
                    engine: AvEngine::Defender,
                };
            }
        };

        let file_size = match Self::file_size(path).await {
            Ok(s) => s,
            Err(e) => {
                warn!("Failed to get file size: {}", e);
                return ScanResult {
                    result: AvResult::Error,
                    threat_name: None,
                    engine: AvEngine::Defender,
                };
            }
        };

        // Check cache
        if let Some(cached) = self.check_cache(&sha256).await {
            debug!("AV cache hit for {}", sha256);
            return ScanResult {
                result: cached.result,
                threat_name: cached.threat_name,
                engine: cached.engine,
            };
        }

        // Perform scan based on platform
        #[cfg(target_os = "windows")]
        let result = self.scan_windows_defender(path).await;

        #[cfg(target_os = "linux")]
        let result = self.scan_clamav(path).await;

        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        let result = ScanResult {
            result: AvResult::Unavailable,
            threat_name: None,
            engine: AvEngine::Defender,
        };

        // Save to cache
        let cache_entry = AvCacheEntry {
            sha256,
            result: result.result.clone(),
            threat_name: result.threat_name.clone(),
            engine: result.engine,
            scanned_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64,
            file_size: file_size as i64,
        };

        if let Err(e) = self.save_cache(&cache_entry).await {
            warn!("Failed to save AV cache: {}", e);
        }

        result
    }

    /// Windows Defender scan via COM IAttachmentExecute
    #[cfg(target_os = "windows")]
    async fn scan_windows_defender(&self, path: &Path) -> ScanResult {
        use windows::Win32::System::Com::*;
        use windows::Win32::UI::Shell::{AttachmentServices, IAttachmentExecute};
        use windows::core::*;

        let path_str = path.to_string_lossy().to_string();
        let wide_path: Vec<u16> = path_str.encode_utf16().chain(Some(0)).collect();

        unsafe {
            // Initialize COM
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

            // Create IAttachmentExecute. `AttachmentServices` is the class GUID;
            // windows-rs 0.60 names it that way, not `CLSID_AttachmentExecute`.
            let attachment_execute: Option<IAttachmentExecute> =
                CoCreateInstance(&AttachmentServices, None, CLSCTX_INPROC_SERVER).ok();

            let Some(attach_exec) = attachment_execute else {
                warn!("Failed to create IAttachmentExecute");
                return ScanResult {
                    result: AvResult::Unavailable,
                    threat_name: None,
                    engine: AvEngine::Defender,
                };
            };

            // Set the file path
            let hr = attach_exec.SetLocalPath(PCWSTR(wide_path.as_ptr()));
            if hr.is_err() {
                warn!("SetLocalPath failed: {:?}", hr);
                return ScanResult {
                    result: AvResult::Error,
                    threat_name: None,
                    engine: AvEngine::Defender,
                };
            }

            // Check policy - this triggers the scan
            let hr = attach_exec.CheckPolicy();
            match hr {
                Ok(_) => ScanResult {
                    result: AvResult::Clean,
                    threat_name: None,
                    engine: AvEngine::Defender,
                },
                Err(e) => {
                    let code = e.code();
                    // S_FALSE (0x00000001) = blocked by policy / threat detected
                    // Other errors = scan failed
                    if code == HRESULT(0x00000001) {
                        ScanResult {
                            result: AvResult::Threat,
                            threat_name: Some(
                                "Windows Defender policy violation / threat detected".into(),
                            ),
                            engine: AvEngine::Defender,
                        }
                    } else {
                        ScanResult {
                            result: AvResult::Error,
                            threat_name: Some(format!("Defender scan error: 0x{:08X}", code.0)),
                            engine: AvEngine::Defender,
                        }
                    }
                }
            }
        }
    }

    /// Linux ClamAV scan
    #[cfg(target_os = "linux")]
    async fn scan_clamav(&self, path: &Path) -> ScanResult {
        let path_str = path.to_string_lossy();

        // Try clamdscan first (daemon, fast)
        let output = Command::new("clamdscan")
            .args(["--fdpass", &path_str])
            .output()
            .await;

        match output {
            Ok(out) if out.status.success() => {
                // Exit code 0 = clean
                return ScanResult {
                    result: AvResult::Clean,
                    threat_name: None,
                    engine: AvEngine::ClamAv,
                };
            }
            Ok(out) => {
                // Exit code 1 = virus found
                let stdout = String::from_utf8_lossy(&out.stdout);
                let threat = stdout
                    .lines()
                    .find(|l| l.contains("FOUND"))
                    .and_then(|l| l.split("FOUND").next())
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| "ClamAV detection".into());

                return ScanResult {
                    result: AvResult::Threat,
                    threat_name: Some(threat),
                    engine: AvEngine::ClamAv,
                };
            }
            Err(_) => {
                // clamdscan not available, try clamscan (slow, no daemon)
                debug!("clamdscan not available, falling back to clamscan");
            }
        }

        // Fallback to clamscan (standalone, slower)
        let output = Command::new("clamscan")
            .args(["--no-summary", &path_str])
            .output()
            .await;

        match output {
            Ok(out) if out.status.success() => ScanResult {
                result: AvResult::Clean,
                threat_name: None,
                engine: AvEngine::ClamAvSlow,
            },
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let threat = stdout
                    .lines()
                    .find(|l| l.contains("FOUND"))
                    .and_then(|l| l.split("FOUND").next())
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| "ClamAV detection".into());

                ScanResult {
                    result: AvResult::Threat,
                    threat_name: Some(threat),
                    engine: AvEngine::ClamAvSlow,
                }
            }
            Err(_) => ScanResult {
                result: AvResult::Unavailable,
                threat_name: Some("ClamAV not installed. Install clamav-daemon for faster scanning or clamav for basic scanning.".into()),
                engine: AvEngine::ClamAv,
            },
        }
    }
}

// Tauri commands
#[tauri::command]
pub async fn av_scan_file(
    path: String,
    db: tauri::State<'_, Database>,
) -> Result<ScanResult, String> {
    let scanner = AntivirusScanner::new(db.inner().clone());
    let result = scanner.scan_file(Path::new(&path)).await;
    Ok(result)
}

#[tauri::command]
pub async fn av_get_cache_stats(
    db: tauri::State<'_, Database>,
) -> Result<serde_json::Value, String> {
    let stats = db.get_av_cache_stats().await.map_err(|e| e.to_string())?;
    Ok(stats)
}

#[tauri::command]
pub async fn av_clear_cache(db: tauri::State<'_, Database>) -> Result<(), String> {
    db.clear_av_cache().await.map_err(|e| e.to_string())
}
