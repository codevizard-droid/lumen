// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Lumen self-update: manifest check, Minisign verification and installation.
//!
//! The manifest (`latest.json`) is the same file Tauri published for 0.1.x,
//! so existing releases and signatures stay valid. Verification mirrors the
//! Tauri updater: the signature is a base64-encoded Minisign signature and
//! the trusted comment must name the same version as the manifest.

use base64::Engine;
use futures_util::StreamExt;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const UPDATE_ENDPOINT: &str =
    "https://github.com/codevizard-droid/lumen/releases/latest/download/latest.json";

/// Base64 of the Minisign public key text (same value as `pubkey` in
/// `src-tauri/tauri.conf.json`).
pub const UPDATE_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEQ3NEMxNkM4REJDQ0VFRUQKUldUdDdzemJ5QlpNMTdGOXdtOTdlcEtXdGFjY0dIQjZEU1Ura1Jua1d1RTI3K1VLbGZESys4aFQK";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LumenUpdateInfo {
    pub current_version: String,
    pub version: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub url: String,
    pub signature: String,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    pub_date: Option<String>,
    platforms: std::collections::HashMap<String, ManifestPlatform>,
}

#[derive(Debug, Deserialize)]
struct ManifestPlatform {
    url: String,
    signature: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPlatform {
    Linux,
    Windows,
    Other,
}

impl TargetPlatform {
    pub fn current() -> Self {
        #[cfg(target_os = "linux")]
        {
            Self::Linux
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            Self::Other
        }
    }
}

/// Manifest platform key for this build. Linux AppImages are a separate
/// artifact from the standalone binary.
pub fn target_key(platform: TargetPlatform, appimage: bool) -> &'static str {
    match platform {
        TargetPlatform::Linux if appimage => "linux-x86_64-appimage",
        TargetPlatform::Linux => "linux-x86_64",
        TargetPlatform::Windows => "windows-x86_64-nsis",
        TargetPlatform::Other => "unknown",
    }
}

fn current_target_key() -> &'static str {
    let appimage = std::env::var_os("APPIMAGE").is_some_and(|v| !v.is_empty());
    target_key(TargetPlatform::current(), appimage)
}

/// Numeric components of a version (`v1.2.3-beta` → `[1, 2, 3]`).
pub fn version_parts(version: &str) -> Vec<u64> {
    let trimmed = version.trim().trim_start_matches(['v', 'V']);
    let core = trimmed
        .split(['-', '+'])
        .next()
        .unwrap_or(trimmed)
        .trim();
    core.split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

/// True when `remote` is a higher version than `current`.
pub fn version_is_newer(remote: &str, current: &str) -> bool {
    let remote = version_parts(remote);
    let current = version_parts(current);
    let len = remote.len().max(current.len());
    for index in 0..len {
        let left = remote.get(index).copied().unwrap_or(0);
        let right = current.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    false
}

fn versions_equal(left: &str, right: &str) -> bool {
    let mut a = version_parts(left);
    let mut b = version_parts(right);
    while a.last() == Some(&0) {
        a.pop();
    }
    while b.last() == Some(&0) {
        b.pop();
    }
    a == b
}

/// Parse `latest.json` and select the artifact for `target`.
pub fn parse_manifest(
    manifest_json: &str,
    current_version: &str,
    target: &str,
) -> Result<Option<LumenUpdateInfo>, String> {
    let manifest: Manifest =
        serde_json::from_str(manifest_json).map_err(|error| format!("invalid manifest: {error}"))?;
    if !version_is_newer(&manifest.version, current_version) {
        return Ok(None);
    }
    let platform = manifest
        .platforms
        .get(target)
        .or_else(|| {
            if target == "windows-x86_64-nsis" {
                manifest.platforms.get("windows-x86_64")
            } else {
                None
            }
        })
        .ok_or_else(|| format!("release {} has no build for {target}", manifest.version))?;
    let notes = manifest
        .notes
        .map(|notes| notes.trim().to_string())
        .filter(|notes| !notes.is_empty());
    Ok(Some(LumenUpdateInfo {
        current_version: current_version.trim_start_matches(['v', 'V']).to_string(),
        version: manifest.version.trim_start_matches(['v', 'V']).to_string(),
        notes,
        pub_date: manifest.pub_date,
        url: platform.url.clone(),
        signature: platform.signature.clone(),
    }))
}

fn endpoint() -> String {
    std::env::var("LUMEN_UPDATE_ENDPOINT")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| UPDATE_ENDPOINT.to_string())
}

/// Fetch `latest.json` and return an update when a newer build exists.
pub async fn check_lumen_update(current_version: &str) -> Result<Option<LumenUpdateInfo>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(format!("Lumen/{current_version}"))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(endpoint())
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "update server returned HTTP {}",
            response.status().as_u16()
        ));
    }
    let body = response.text().await.map_err(|error| error.to_string())?;
    parse_manifest(&body, current_version, current_target_key())
}

fn decode_base64_text(encoded: &str, label: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|error| format!("{label} is not valid base64: {error}"))?;
    String::from_utf8(bytes).map_err(|error| format!("{label} is not UTF-8: {error}"))
}

fn trusted_version(comment: &str) -> Option<&str> {
    comment
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"))
}

/// Verify a base64 Minisign signature over `data`, requiring the trusted
/// comment to name `announced_version` (like Tauri's `requireSignedVersion`).
pub fn verify_update_signature(
    data: &[u8],
    signature_base64: &str,
    pubkey_base64: &str,
    announced_version: &str,
) -> Result<(), String> {
    let pubkey_text = decode_base64_text(pubkey_base64, "update public key")?;
    let public_key =
        PublicKey::decode(&pubkey_text).map_err(|error| format!("invalid public key: {error}"))?;
    let signature_text = decode_base64_text(signature_base64, "update signature")?;
    let signature = Signature::decode(&signature_text)
        .map_err(|error| format!("invalid signature: {error}"))?;
    public_key
        .verify(data, &signature, true)
        .map_err(|error| format!("signature verification failed: {error}"))?;
    let signed_version = trusted_version(signature.trusted_comment())
        .ok_or_else(|| "signature does not name a version".to_string())?;
    if !versions_equal(signed_version, announced_version) {
        return Err(format!(
            "signature was made for version {signed_version}, manifest says {announced_version}"
        ));
    }
    Ok(())
}

/// Download the update artifact and verify its signature before returning
/// the bytes. `progress(downloaded, total)` is called after every chunk.
pub async fn download_update(
    info: &LumenUpdateInfo,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20 * 60))
        .user_agent(format!("Lumen/{}", info.current_version))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(&info.url)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "update download returned HTTP {}",
            response.status().as_u16()
        ));
    }
    let total = response.content_length();
    let mut bytes = Vec::with_capacity(total.unwrap_or(0) as usize);
    let mut downloaded = 0u64;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| error.to_string())?;
        bytes.extend_from_slice(&chunk);
        downloaded += chunk.len() as u64;
        progress(downloaded, total);
    }
    verify_update_signature(&bytes, &info.signature, UPDATE_PUBKEY, &info.version)?;
    Ok(bytes)
}

/// Replace `target` with `bytes` using a same-directory staging file and an
/// atomic rename, keeping it executable (Linux standalone binary / AppImage).
#[cfg(target_os = "linux")]
fn write_replacement(target: &Path, bytes: &[u8], version: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let parent = target
        .parent()
        .ok_or_else(|| "installed executable has no parent directory".to_string())?;
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("lumen");
    let staging = parent.join(format!(".{file_name}.update-{version}"));
    std::fs::write(&staging, bytes)
        .map_err(|error| format!("could not write update next to {}: {error}", target.display()))?;
    let mut permissions = std::fs::metadata(&staging)
        .map_err(|error| error.to_string())?
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&staging, permissions).map_err(|error| error.to_string())?;
    std::fs::rename(&staging, target).map_err(|error| {
        let _ = std::fs::remove_file(&staging);
        format!("could not replace {}: {error}", target.display())
    })
}

/// Install verified update bytes over the running executable (Linux) or hand
/// them to the signed NSIS installer in silent mode (Windows). Returns the
/// installed binary path or the downloaded installer path. On Windows the
/// installer stops the running app, replaces it and starts the new version;
/// the caller exits without relaunching the old executable.
pub fn install_update(bytes: &[u8], info: &LumenUpdateInfo) -> Result<PathBuf, String> {
    #[cfg(target_os = "linux")]
    {
        let target = match std::env::var_os("APPIMAGE").filter(|value| !value.is_empty()) {
            Some(appimage) => PathBuf::from(appimage),
            None => std::env::current_exe().map_err(|error| error.to_string())?,
        };
        write_replacement(&target, bytes, &info.version)?;
        Ok(target)
    }
    #[cfg(target_os = "windows")]
    {
        let installer = std::env::temp_dir().join(format!("Lumen_{}_x64-setup.exe", info.version));
        std::fs::write(&installer, bytes)
            .map_err(|error| format!("could not write {}: {error}", installer.display()))?;
        std::process::Command::new(&installer)
            .arg("/S")
            .spawn()
            .map_err(|error| format!("could not start installer: {error}"))?;
        Ok(installer)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (bytes, info);
        Err("self-update is not supported on this platform".to_string())
    }
}

/// Path of the executable to start after an update was installed.
pub fn relaunch_path(info: &LumenUpdateInfo, installed: &Path) -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        let _ = info;
        installed.to_path_buf()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = info;
        std::env::current_exe().unwrap_or_else(|_| installed.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    const MANIFEST: &str = r#"{
        "version": "0.2.0",
        "notes": "  Big update  ",
        "pub_date": "2026-12-21T10:00:00Z",
        "platforms": {
            "linux-x86_64": { "url": "https://example.test/lumen-linux-x86_64", "signature": "sig-linux" },
            "linux-x86_64-appimage": { "url": "https://example.test/Lumen.AppImage", "signature": "sig-appimage" },
            "windows-x86_64": { "url": "https://example.test/Lumen-setup.exe", "signature": "sig-win" }
        }
    }"#;

    // Throwaway key and "tauri signer sign --app-version 2.0.0" signature
    // over the payload `test` (same vector as tauri-plugin-updater tests).
    const VERSIONED_PUBLIC_KEY: &str = "untrusted comment: minisign public key: A49EF4746FA6E6D7\nRWTX5qZvdPSepDGWg2bz8n6ArQnBMwgQK1geVosorcbLzcunD+KJ+cYe";
    const VERSIONED_SIGNATURE: &str = "untrusted comment: signature from tauri secret key\nRUTX5qZvdPSepPF2zsjvP/L/TQtBLRnWRvaq+4omK1UEugtQp/USrGiI1v762sDy3id3aor7bRC9ETyeot6lMHHrWoZ5hjUM1Qc=\ntrusted comment: timestamp:1791649051\tfile:payload\tversion:2.0.0\nDDq2CLOEl5cQmC2eJRHlnZPVViOZsu1CjpPKQoei4A/XBfkDqGO0B+QMrcrHgEQ5qV3mne75tdFWhJpqUXh9AA==";

    fn encode(value: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(value)
    }

    #[test]
    fn version_comparison_handles_prefixes_and_prereleases() {
        assert!(version_is_newer("0.2.0", "0.1.6"));
        assert!(version_is_newer("v1.0.0", "0.9.9"));
        assert!(version_is_newer("0.1.10", "0.1.9"));
        assert!(!version_is_newer("0.1.6", "0.1.6"));
        assert!(!version_is_newer("0.1.5", "0.1.6"));
        assert!(!version_is_newer("0.2.0-beta.1", "0.2.0"));
        assert_eq!(version_parts("v1.2.3-rc1"), vec![1, 2, 3]);
        assert!(versions_equal("v0.2.0", "0.2"));
    }

    #[test]
    fn manifest_picks_platform_and_ignores_same_or_older() {
        let update = parse_manifest(MANIFEST, "0.1.6", "linux-x86_64")
            .unwrap()
            .unwrap();
        assert_eq!(update.version, "0.2.0");
        assert_eq!(update.current_version, "0.1.6");
        assert_eq!(update.notes.as_deref(), Some("Big update"));
        assert_eq!(update.url, "https://example.test/lumen-linux-x86_64");
        assert_eq!(update.signature, "sig-linux");

        let appimage = parse_manifest(MANIFEST, "0.1.6", "linux-x86_64-appimage")
            .unwrap()
            .unwrap();
        assert_eq!(appimage.url, "https://example.test/Lumen.AppImage");

        assert!(parse_manifest(MANIFEST, "0.2.0", "linux-x86_64")
            .unwrap()
            .is_none());
        assert!(parse_manifest(MANIFEST, "9.0.0", "linux-x86_64")
            .unwrap()
            .is_none());
        let windows = parse_manifest(MANIFEST, "0.1.6", "windows-x86_64-nsis")
            .unwrap()
            .unwrap();
        assert_eq!(windows.url, "https://example.test/Lumen-setup.exe");
        assert!(parse_manifest(MANIFEST, "0.1.6", "macos-arm64").is_err());
        assert!(parse_manifest("not json", "0.1.6", "linux-x86_64").is_err());
        assert_eq!(target_key(TargetPlatform::Linux, false), "linux-x86_64");
        assert_eq!(target_key(TargetPlatform::Linux, true), "linux-x86_64-appimage");
        assert_eq!(target_key(TargetPlatform::Windows, false), "windows-x86_64-nsis");
    }

    #[test]
    fn signature_verifies_and_checks_signed_version() {
        let pubkey = encode(VERSIONED_PUBLIC_KEY);
        let signature = encode(VERSIONED_SIGNATURE);
        assert!(verify_update_signature(b"test", &signature, &pubkey, "2.0.0").is_ok());
        assert!(verify_update_signature(b"test", &signature, &pubkey, "v2.0").is_ok());
        assert!(verify_update_signature(b"test", &signature, &pubkey, "2.0.1").is_err());
        assert!(verify_update_signature(b"tampered", &signature, &pubkey, "2.0.0").is_err());
        assert!(verify_update_signature(b"test", "AAAA", &pubkey, "2.0.0").is_err());
        assert!(verify_update_signature(b"test", &signature, "AAAA", "2.0.0").is_err());
        assert!(decode_base64_text("!!!", "test").is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn replacement_is_executable_and_keeps_no_staging_file() {
        use std::os::unix::fs::PermissionsExt;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("lumen-updater-test-{stamp}"));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("lumen");
        std::fs::write(&target, b"old").unwrap();
        write_replacement(&target, b"new-binary", "0.2.0").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"new-binary");
        let mode = std::fs::metadata(&target).unwrap().permissions().mode();
        assert_ne!(mode & 0o111, 0);
        let staging = dir.join(".lumen.update-0.2.0");
        assert!(!staging.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
