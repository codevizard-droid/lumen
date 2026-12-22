// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

/// Heuristic risk assessment for a search result / download.
/// Returns one of: "safe", "caution", "danger".

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceClass {
    Attributed,   // GitHub, Archive.org - publisher identity or structured metadata
    Unattributed, // Web, Torrent - no verified publisher identity
}

impl SourceClass {
    pub fn from_source(source: &str) -> Self {
        match source {
            "GitHub" | "Archive.org" => SourceClass::Attributed,
            _ => SourceClass::Unattributed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactClass {
    Executable,   // .exe, .msi, .bat, .cmd, .ps1, .scr, .vbs, .jar, .app, .dmg, .pkg, .appimage, .deb, .rpm, .apk, .bin, .iso
    NonExecutable, // documents, media, source archives, plain data
    Unknown,       // no reliable filename or content type
}

impl ArtifactClass {
    pub fn from_filename(filename: &str) -> Self {
        let lower = filename.to_lowercase();
        let executable_exts = [
            ".exe", ".msi", ".bat", ".cmd", ".ps1", ".scr", ".vbs", ".jar",
            ".app", ".dmg", ".pkg", ".appimage", ".deb", ".rpm", ".apk", ".bin", ".iso",
        ];
        if executable_exts.iter().any(|ext| lower.ends_with(ext)) {
            ArtifactClass::Executable
        } else if lower.contains('.') {
            ArtifactClass::NonExecutable
        } else {
            ArtifactClass::Unknown
        }
    }
    
    pub fn from_content_type(content_type: Option<&str>, filename: &str) -> Self {
        if let Some(ct) = content_type {
            let ct = ct.to_lowercase();
            // Executable content types
            if ct.starts_with("application/") 
                && (ct.contains("octet-stream") 
                    || ct.contains("x-msdownload")
                    || ct.contains("x-executable")
                    || ct.contains("x-sh")
                    || ct.contains("x-msi")
                    || ct.contains("vnd.debian")
                    || ct.contains("vnd.rpm")
                    || ct.contains("x-apple-diskimage")
                    || ct.contains("java-archive")
                    || ct.contains("x-iso9660")
                    || ct.contains("x-rar")
                    || ct.contains("x-7z-compressed")) {
                return ArtifactClass::Executable;
            }
            // Archive content types - treat as NonExecutable
            if ct.starts_with("application/") 
                && (ct.contains("zip")
                    || ct.contains("gzip")
                    || ct.contains("x-tar")
                    || ct.contains("x-bzip2")
                    || ct.contains("x-xz")
                    || ct.contains("x-compress")) {
                return ArtifactClass::NonExecutable;
            }
            if ct.starts_with("text/") 
                || ct.starts_with("image/") 
                || ct.starts_with("audio/") 
                || ct.starts_with("video/")
                || ct.contains("pdf")
                || ct.contains("epub") {
                return ArtifactClass::NonExecutable;
            }
        }
        Self::from_filename(filename)
    }
}

pub fn assess_risk_provisional(_title: &str, url: &str, source: &str) -> String {
    let source_class = SourceClass::from_source(source);
    let artifact_class = ArtifactClass::from_filename(url);
    
    let risk = match (source_class, artifact_class) {
        (SourceClass::Attributed, ArtifactClass::NonExecutable) => "safe",
        (SourceClass::Attributed, ArtifactClass::Executable) => "caution",
        (SourceClass::Attributed, ArtifactClass::Unknown) => "caution",
        (SourceClass::Unattributed, ArtifactClass::NonExecutable) => "caution",
        (SourceClass::Unattributed, ArtifactClass::Executable) => "danger",
        (SourceClass::Unattributed, ArtifactClass::Unknown) => "danger",
    };
    risk.into()
}

pub fn assess_risk_final(_url: &str, filename: &str, content_type: Option<&str>, source: &str) -> String {
    let source_class = SourceClass::from_source(source);
    let artifact_class = ArtifactClass::from_content_type(content_type, filename);
    
    let risk = match (source_class, artifact_class) {
        (SourceClass::Attributed, ArtifactClass::NonExecutable) => "safe",
        (SourceClass::Attributed, ArtifactClass::Executable) => "caution",
        (SourceClass::Attributed, ArtifactClass::Unknown) => "caution",
        (SourceClass::Unattributed, ArtifactClass::NonExecutable) => "caution",
        (SourceClass::Unattributed, ArtifactClass::Executable) => "danger",
        (SourceClass::Unattributed, ArtifactClass::Unknown) => "danger",
    };
    risk.into()
}

#[allow(dead_code)]
pub fn assess_risk_combined(provisional: &str, final_risk: &str) -> String {
    // Return the maximum risk level
    let risk_order = ["safe", "caution", "danger"];
    let prov_idx = risk_order.iter().position(|&r| r == provisional).unwrap_or(0);
    let final_idx = risk_order.iter().position(|&r| r == final_risk).unwrap_or(0);
    risk_order[prov_idx.max(final_idx)].into()
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_source_class() {
        assert_eq!(SourceClass::from_source("GitHub"), SourceClass::Attributed);
        assert_eq!(SourceClass::from_source("Archive.org"), SourceClass::Attributed);
        assert_eq!(SourceClass::from_source("Torrent"), SourceClass::Unattributed);
        assert_eq!(SourceClass::from_source("Web"), SourceClass::Unattributed);
        assert_eq!(SourceClass::from_source("Unknown"), SourceClass::Unattributed);
    }
    
    #[test]
    fn test_artifact_class_from_filename() {
        assert_eq!(ArtifactClass::from_filename("app.exe"), ArtifactClass::Executable);
        assert_eq!(ArtifactClass::from_filename("install.msi"), ArtifactClass::Executable);
        assert_eq!(ArtifactClass::from_filename("script.ps1"), ArtifactClass::Executable);
        assert_eq!(ArtifactClass::from_filename("package.deb"), ArtifactClass::Executable);
        assert_eq!(ArtifactClass::from_filename("app.AppImage"), ArtifactClass::Executable);
        assert_eq!(ArtifactClass::from_filename("document.pdf"), ArtifactClass::NonExecutable);
        assert_eq!(ArtifactClass::from_filename("video.mp4"), ArtifactClass::NonExecutable);
        assert_eq!(ArtifactClass::from_filename("archive.tar.gz"), ArtifactClass::NonExecutable);
        assert_eq!(ArtifactClass::from_filename("README"), ArtifactClass::Unknown);
    }
    
    #[test]
    fn test_provisional_risk_matrix() {
        // Attributed + NonExecutable = safe
        assert_eq!(assess_risk_provisional("repo", "https://github.com/user/repo", "GitHub"), "safe");
        // Attributed + Executable = caution
        assert_eq!(assess_risk_provisional("app.exe", "https://github.com/user/app.exe", "GitHub"), "caution");
        // Unattributed + NonExecutable = caution
        assert_eq!(assess_risk_provisional("doc.pdf", "https://example.com/doc.pdf", "Web"), "caution");
        // Unattributed + Executable = danger
        assert_eq!(assess_risk_provisional("malware.exe", "https://example.com/malware.exe", "Web"), "danger");
        assert_eq!(assess_risk_provisional("torrent.exe", "magnet:?xt=urn:btih:...&dn=torrent.exe", "Torrent"), "danger");
    }
    
    #[test]
    fn test_final_risk_matrix() {
        // Attributed + NonExecutable = safe
        assert_eq!(assess_risk_final("https://github.com/user/repo/releases/download/v1.0/app.tar.gz", "app.tar.gz", Some("application/gzip"), "GitHub"), "safe");
        // Attributed + Executable = caution
        assert_eq!(assess_risk_final("https://github.com/user/app/releases/download/v1.0/app.exe", "app.exe", Some("application/octet-stream"), "GitHub"), "caution");
        // Unattributed + NonExecutable = caution
        assert_eq!(assess_risk_final("https://archive.org/download/item/file.pdf", "file.pdf", Some("application/pdf"), "Archive.org"), "safe"); // Archive.org is Attributed
        assert_eq!(assess_risk_final("https://example.com/file.pdf", "file.pdf", Some("application/pdf"), "Web"), "caution");
        // Unattributed + Executable = danger
        assert_eq!(assess_risk_final("https://example.com/app.exe", "app.exe", Some("application/octet-stream"), "Web"), "danger");
        assert_eq!(assess_risk_final("magnet:?xt=urn:btih:...", "app.exe", None, "Torrent"), "danger");
    }
    
    #[test]
    fn test_combined_risk() {
        assert_eq!(assess_risk_combined("safe", "caution"), "caution");
        assert_eq!(assess_risk_combined("caution", "safe"), "caution");
        assert_eq!(assess_risk_combined("safe", "danger"), "danger");
        assert_eq!(assess_risk_combined("danger", "caution"), "danger");
        assert_eq!(assess_risk_combined("caution", "caution"), "caution");
    }
}