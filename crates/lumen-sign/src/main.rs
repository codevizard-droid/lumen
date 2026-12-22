// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Sign a Lumen release artifact with the project's Minisign update key.
//!
//! The output is `<file>.sig`, containing the base64-encoded Minisign
//! signature box with a trusted comment of the form
//! `timestamp:<unix>\tfile:<name>\tversion:<version>`. This is byte-for-byte
//! compatible with what `tauri signer sign --app-version` produced for
//! 0.1.x, so the existing key, the existing `.sig` files and the existing
//! `latest.json` verifier keep working.
//!
//! Usage:
//!   TAURI_SIGNING_PRIVATE_KEY=<base64 or path> \
//!   TAURI_SIGNING_PRIVATE_KEY_PASSWORD=<password> \
//!   lumen-sign <version> <file> [<file>...]
//!
//! `TAURI_SIGNING_PRIVATE_KEY` accepts the base64-encoded key file (the
//! format of the existing GitHub secret), the raw key file content, or a
//! path to the key file.

use base64::Engine;
use minisign::{SecretKeyBox, sign};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const KEY_ENV: &str = "TAURI_SIGNING_PRIVATE_KEY";
const PASSWORD_ENV: &str = "TAURI_SIGNING_PRIVATE_KEY_PASSWORD";
const FALLBACK_KEY_ENV: &str = "LUMEN_SIGNING_PRIVATE_KEY";
const FALLBACK_PASSWORD_ENV: &str = "LUMEN_SIGNING_PRIVATE_KEY_PASSWORD";

fn decode_key(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("update signing key is empty".to_string());
    }

    let content = if Path::new(trimmed).is_file() {
        fs::read_to_string(trimmed).map_err(|error| format!("could not read key file: {error}"))?
    } else {
        trimmed.to_string()
    };
    let content = content.trim();

    // The GitHub secret is base64 of the key file content.
    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(content) {
        if let Ok(text) = String::from_utf8(bytes) {
            if text.contains("untrusted comment:") {
                return Ok(text);
            }
        }
    }
    if content.contains("untrusted comment:") {
        return Ok(content.to_string());
    }
    Err("update signing key is neither base64-encoded nor a Minisign secret key".to_string())
}

fn signature_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".sig");
    PathBuf::from(name)
}

fn sign_file(
    secret_key: &minisign::SecretKey,
    path: &Path,
    version: &str,
) -> Result<PathBuf, String> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("invalid artifact path: {}", path.display()))?;
    if file_name.contains(['\t', '\r', '\n']) {
        return Err(format!(
            "cannot sign {file_name:?}: file name contains a tab or newline"
        ));
    }
    if version.contains(['\t', '\r', '\n']) {
        return Err(format!(
            "cannot sign as {version:?}: version contains a tab or newline"
        ));
    }
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs();
    let trusted_comment = format!("timestamp:{timestamp}\tfile:{file_name}\tversion:{version}");
    let reader = BufReader::new(
        File::open(path).map_err(|error| format!("could not open {}: {error}", path.display()))?,
    );
    let signature_box = sign(
        None,
        secret_key,
        reader,
        Some(trusted_comment.as_str()),
        Some("signature from tauri secret key"),
    )
    .map_err(|error| format!("could not sign {}: {error}", path.display()))?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(signature_box.to_string());
    let out = signature_path(path);
    fs::write(&out, encoded.as_bytes())
        .map_err(|error| format!("could not write {}: {error}", out.display()))?;
    Ok(out)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("lumen-sign: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 || args[0] == "-h" || args[0] == "--help" {
        return Err("usage: lumen-sign <version> <file> [<file>...]".to_string());
    }
    let version = args[0].trim().trim_start_matches(['v', 'V']);
    if version.is_empty() {
        return Err("version must not be empty".to_string());
    }
    let raw_key = std::env::var(KEY_ENV)
        .or_else(|_| std::env::var(FALLBACK_KEY_ENV))
        .map_err(|_| format!("{KEY_ENV} is not set"))?;
    let password = std::env::var(PASSWORD_ENV)
        .or_else(|_| std::env::var(FALLBACK_PASSWORD_ENV))
        .unwrap_or_default();
    let decoded = decode_key(&raw_key)?;
    let key_box =
        SecretKeyBox::from_string(&decoded).map_err(|error| format!("invalid key: {error}"))?;
    let secret_key = key_box
        .into_secret_key(Some(password))
        .map_err(|error| format!("could not decrypt key: {error}"))?;

    for path in &args[1..] {
        let path = Path::new(path);
        if !path.is_file() {
            return Err(format!("artifact not found: {}", path.display()));
        }
        let out = sign_file(&secret_key, path, version)?;
        println!("Signed {} -> {}", path.display(), out.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Same throwaway encrypted key (empty password) as tauri-cli tests.
    const TEST_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHJzaWduIGVuY3J5cHRlZCBzZWNyZXQga2V5ClJXUlRZMEl5dkpDN09RZm5GeVAzc2RuYlNzWVVJelJRQnNIV2JUcGVXZUplWXZXYXpqUUFBQkFBQUFBQUFBQUFBQUlBQUFBQTZrN2RnWGh5dURxSzZiL1ZQSDdNcktiaHRxczQwMXdQelRHbjRNcGVlY1BLMTBxR2dpa3I3dDE1UTVDRDE4MXR4WlQwa1BQaXdxKy9UU2J2QmVSNXhOQWFDeG1GSVllbUNpTGJQRkhhTnROR3I5RmdUZi90OGtvaGhJS1ZTcjdZU0NyYzhQWlQ5cGM9Cg==";

    #[test]
    fn decodes_base64_and_raw_keys() {
        let decoded = decode_key(TEST_KEY).unwrap();
        assert!(decoded.starts_with("untrusted comment:"));
        assert_eq!(decode_key(&decoded).unwrap().trim(), decoded.trim());
    }

    #[test]
    fn signs_with_versioned_trusted_comment() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("lumen-sign-test-{stamp}"));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("payload.bin");
        fs::write(&path, b"TAURI").unwrap();
        let decoded = decode_key(TEST_KEY).unwrap();
        let key_box = SecretKeyBox::from_string(&decoded).unwrap();
        let secret_key = key_box.into_secret_key(Some(String::new())).unwrap();
        let out = sign_file(&secret_key, &path, "0.1.7").unwrap();
        let encoded = fs::read_to_string(&out).unwrap();
        let decoded_sig = base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .unwrap();
        let text = String::from_utf8(decoded_sig.clone()).unwrap();
        assert!(text.contains("trusted comment: timestamp:"));
        assert!(text.contains("\tfile:payload.bin\tversion:0.1.7\n"));

        let public_key = minisign::PublicKey::from_secret_key(&secret_key).unwrap();
        let signature_box = minisign::SignatureBox::from_string(&text).unwrap();
        minisign::verify(
            &public_key,
            &signature_box,
            std::io::Cursor::new(b"TAURI"),
            true,
            false,
            true,
        )
        .unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}
