// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Persisted application settings shared by every interface adapter.

use crate::db::Database;
use serde::{Deserialize, Serialize};

pub const MIN_CONCURRENT_DOWNLOADS: usize = 1;
pub const MAX_CONCURRENT_DOWNLOADS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    /// Empty means "use the system Downloads folder".
    pub download_dir: String,
    pub concurrent_downloads: usize,
    pub theme: String,
    pub language: String,
    pub auto_open_downloads: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            download_dir: String::new(),
            concurrent_downloads: 3,
            theme: "system".to_string(),
            language: "en".to_string(),
            auto_open_downloads: false,
        }
    }
}

impl AppSettings {
    /// Clamp and sanitize values loaded from disk or edited by the user.
    pub fn normalize(&mut self) {
        self.download_dir = self.download_dir.trim().to_string();
        self.concurrent_downloads = self
            .concurrent_downloads
            .clamp(MIN_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS);
        self.theme = match self.theme.trim().to_lowercase().as_str() {
            "dark" => "dark".to_string(),
            "light" => "light".to_string(),
            _ => "system".to_string(),
        };
        self.language = match self.language.trim().to_lowercase().as_str() {
            "uk" => "uk".to_string(),
            "ru" => "ru".to_string(),
            _ => "en".to_string(),
        };
    }

    pub fn language_index(&self) -> i32 {
        match self.language.as_str() {
            "uk" => 1,
            "ru" => 2,
            _ => 0,
        }
    }

    pub fn language_code(index: i32) -> &'static str {
        match index {
            1 => "uk",
            2 => "ru",
            _ => "en",
        }
    }

    pub fn pairs(&self) -> Vec<(String, String)> {
        let mut settings = self.clone();
        settings.normalize();
        vec![
            ("download_dir".into(), settings.download_dir),
            (
                "concurrent_downloads".into(),
                settings.concurrent_downloads.to_string(),
            ),
            ("theme".into(), settings.theme),
            ("language".into(), settings.language),
            (
                "auto_open_downloads".into(),
                settings.auto_open_downloads.to_string(),
            ),
        ]
    }

    pub fn apply_pairs(&mut self, pairs: &[(String, String)]) {
        for (key, value) in pairs {
            match key.as_str() {
                "download_dir" => self.download_dir = value.clone(),
                "concurrent_downloads" => {
                    if let Ok(limit) = value.trim().parse::<usize>() {
                        self.concurrent_downloads = limit;
                    }
                }
                "theme" => self.theme = value.clone(),
                "language" => self.language = value.clone(),
                "auto_open_downloads" => {
                    self.auto_open_downloads = matches!(
                        value.trim().to_lowercase().as_str(),
                        "true" | "1" | "yes"
                    )
                }
                _ => {}
            }
        }
        self.normalize();
    }
}

pub async fn load(db: &Database) -> AppSettings {
    let mut settings = AppSettings::default();
    match db.get_all_settings().await {
        Ok(rows) => {
            let pairs: Vec<(String, String)> =
                rows.into_iter().map(|row| (row.key, row.value)).collect();
            settings.apply_pairs(&pairs);
        }
        Err(_) => {}
    }
    settings
}

pub async fn save(db: &Database, settings: &AppSettings) -> Result<AppSettings, String> {
    let mut normalized = settings.clone();
    normalized.normalize();
    for (key, value) in normalized.pairs() {
        db.set_setting(&key, &value)
            .await
            .map_err(|error| error.to_string())?;
    }
    Ok(normalized)
}

pub async fn reset(db: &Database) -> Result<AppSettings, String> {
    save(db, &AppSettings::default()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_clamps_and_validates() {
        let mut settings = AppSettings {
            download_dir: "  /tmp/dl  ".into(),
            concurrent_downloads: 99,
            theme: "DISCO".into(),
            language: "de".into(),
            auto_open_downloads: true,
        };
        settings.normalize();
        assert_eq!(settings.download_dir, "/tmp/dl");
        assert_eq!(settings.concurrent_downloads, 8);
        assert_eq!(settings.theme, "system");
        assert_eq!(settings.language, "en");
        settings.concurrent_downloads = 0;
        settings.theme = "Light".into();
        settings.language = "UK".into();
        settings.normalize();
        assert_eq!(settings.concurrent_downloads, 1);
        assert_eq!(settings.theme, "light");
        assert_eq!(settings.language, "uk");
    }

    #[test]
    fn pairs_roundtrip_through_apply_pairs() {
        let original = AppSettings {
            download_dir: "/tmp/custom".into(),
            concurrent_downloads: 5,
            theme: "dark".into(),
            language: "ru".into(),
            auto_open_downloads: true,
        };
        let pairs = original.pairs();
        let mut restored = AppSettings::default();
        restored.apply_pairs(&pairs);
        assert_eq!(restored, original);
        let mut parsed = AppSettings::default();
        parsed.apply_pairs(&[
            ("concurrent_downloads".into(), "nope".into()),
            ("auto_open_downloads".into(), "true".into()),
        ]);
        assert_eq!(parsed.concurrent_downloads, 3);
        assert!(parsed.auto_open_downloads);
        assert_eq!(AppSettings::language_code(2), "ru");
        assert_eq!(original.language_index(), 2);
    }

    #[test]
    fn defaults_match_react_settings() {
        let defaults = AppSettings::default();
        assert_eq!(defaults.concurrent_downloads, 3);
        assert_eq!(defaults.theme, "system");
        assert_eq!(defaults.language, "en");
        assert!(!defaults.auto_open_downloads);
        assert!(defaults.download_dir.is_empty());
        assert_eq!(defaults.language_index(), 0);
    }
}
