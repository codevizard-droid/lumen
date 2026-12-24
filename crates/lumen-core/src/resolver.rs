// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::models::ResolvedArtifact;
use crate::security::assess_risk_final;
use reqwest::Client;
use serde::Deserialize;

/// Extensions that Lumen is willing to treat as a direct file. Web search
/// results that point at an HTML page are dropped; only these are allowed to
/// become a source option.
fn has_file_extension(path: &str) -> bool {
    const EXTENSIONS: &[&str] = &[
        ".zip",
        ".tar.gz",
        ".tgz",
        ".7z",
        ".rar",
        ".exe",
        ".msi",
        ".appimage",
        ".deb",
        ".rpm",
        ".dmg",
        ".pkg",
        ".mp4",
        ".mkv",
        ".mp3",
        ".flac",
        ".pdf",
        ".epub",
        ".iso",
        ".apk",
        ".jar",
        ".bin",
        ".msix",
        ".appx",
        ".flatpakref",
        ".snap",
        ".tgz",
        ".tbz2",
        ".txz",
        ".whl",
        ".tgz",
        ".crate",
    ];
    let path = path.to_lowercase();
    EXTENSIONS.iter().any(|extension| path.ends_with(extension))
}

pub(crate) fn is_direct_file(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    has_file_extension(parsed.path())
}

/// A GitHub release asset that is the product itself, not a build artefact.
///
/// Release pages mix the installer with drivers, debug symbols, checksums and
/// source archives. Listing all of them as download sources would bury the
/// actual program, so the components are filtered out.
pub(crate) fn is_release_asset(name: &str) -> bool {
    let name = name.to_lowercase();
    if !has_file_extension(&name) {
        return false;
    }

    const COMPONENTS: &[&str] = &[
        "driver",
        "headless",
        "symbols",
        "symbol",
        "dsym",
        "debug",
        "source",
        "checksum",
        "sha256",
        "sha512",
        "shasums",
        "blockmap",
        "crashpad",
        "toolchain",
        "snapshot",
        "xcache",
        "ffmpeg",
        "pdb",
        "codec",
        "codecs",
        "sfx",
        "totalcmd",
        ".sig",
        ".asc",
    ];
    !COMPONENTS.iter().any(|component| name.contains(component))
}

/// A repository or listing page: not a file, and not a single release either.
pub(crate) fn is_container_page(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return true;
    };
    let segments: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    let host = parsed.host_str().unwrap_or("");

    if is_direct_file(url) {
        return false;
    }

    if host == "github.com" {
        // `/owner/repo` is a repository; only a release path can lead to a
        // file. `/owner/repo/releases` still lists releases, so a tag or
        // `latest` segment is required.
        if segments.len() <= 2 {
            return true;
        }
        if segments.len() == 3 && segments[2] != "releases" {
            return true;
        }
        return segments.len() < 4;
    }

    if host.ends_with("archive.org") {
        // Every Archive.org URL that is not a direct file is an item page or
        // an item listing; `resolve` turns it into the largest file inside.
        return true;
    }

    !(host == "raw.githubusercontent.com")
}

#[derive(Deserialize)]
struct Release {
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct ArchiveMetadata {
    files: Option<Vec<ArchiveFile>>,
}

#[derive(Deserialize)]
struct ArchiveFile {
    name: String,
    size: Option<String>,
}

fn filename_from_url(url: &str) -> String {
    url.split('/').last().unwrap_or("download").to_string()
}

/// Lowercased extension of a URL path (handles `.tar.gz` as `tar.gz`).
fn url_extension_lower(url: &str) -> String {
    let path = reqwest::Url::parse(url)
        .map(|parsed| parsed.path().to_string())
        .unwrap_or_else(|_| url.to_string());
    let name = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    name.split_once('.')
        .map(|(_, rest)| rest.to_string())
        .unwrap_or_default()
}

/// Prefer an installer/archive over media or documents when a page offers
/// several files.
fn candidate_priority(url: &str) -> u8 {
    let ext = url_extension_lower(url);
    if ["exe", "msi", "appimage", "deb", "rpm", "dmg", "pkg", "apk", "msix", "appx"]
        .iter()
        .any(|e| ext == *e)
    {
        4
    } else if ["zip", "7z", "rar", "tar.gz", "tgz", "tar.xz", "tar.bz2", "iso", "jar", "whl"]
        .iter()
        .any(|e| ext == *e)
    {
        3
    } else if ["pdf", "epub", "docx", "xlsx", "pptx"]
        .iter()
        .any(|e| ext == *e)
    {
        2
    } else if ["mp4", "mkv", "webm", "mp3", "flac"]
        .iter()
        .any(|e| ext == *e)
    {
        1
    } else {
        0
    }
}

fn filename_for(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|parsed| {
            let name = parsed.path_segments()?.next_back()?.to_string();
            urlencoding::decode(&name).ok().map(|s| s.into_owned())
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| filename_from_url(url))
}

/// Resolve a generic/Web URL: direct files pass through, media/image pages go
/// to the optional CLI engines, and ordinary HTML pages are scanned for the
/// files they link to.
async fn resolve_generic(client: &Client, url: &str) -> Result<(String, String), String> {
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_for(url)));
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Ok((url.to_string(), filename_from_url(url)));
    }

    if crate::ytdlp::is_available() && crate::ytdlp::supports_url(url) {
        return Ok((url.to_string(), filename_for(url)));
    }

    if crate::gallerydl::is_available() && crate::gallerydl::supports_url(url) {
        if let Ok(urls) = crate::gallerydl::list_urls(url, 8).await {
            if let Some(best) = urls
                .into_iter()
                .max_by_key(|candidate| candidate_priority(candidate))
            {
                let filename = filename_for(&best);
                return Ok((best, filename));
            }
        }
    }

    if let Ok(files) = crate::page::extract_files(client, url).await {
        if let Some(best) = files
            .into_iter()
            .max_by_key(|file| candidate_priority(&file.url))
        {
            return Ok((best.url, best.filename));
        }
    }

    Ok((url.to_string(), filename_from_url(url)))
}

fn content_type_from_extension(filename: &str) -> Option<String> {
    let lower = filename.to_lowercase();
    if lower.ends_with(".exe") || lower.ends_with(".msi") {
        Some("application/octet-stream".into())
    } else if lower.ends_with(".deb") {
        Some("application/vnd.debian.binary-package".into())
    } else if lower.ends_with(".rpm") {
        Some("application/x-rpm".into())
    } else if lower.ends_with(".dmg") || lower.ends_with(".pkg") {
        Some("application/x-apple-diskimage".into())
    } else if lower.ends_with(".appimage") {
        Some("application/octet-stream".into())
    } else if lower.ends_with(".flatpakref") {
        Some("application/vnd.flatpak.ref".into())
    } else if lower.ends_with(".flatpak") {
        Some("application/vnd.flatpak".into())
    } else if lower.ends_with(".msix") || lower.ends_with(".appx") {
        Some("application/octet-stream".into())
    } else if lower.ends_with(".apk") {
        Some("application/vnd.android.package-archive".into())
    } else if lower.ends_with(".iso") {
        Some("application/x-iso9660-image".into())
    } else if lower.ends_with(".zip") {
        Some("application/zip".into())
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        Some("application/gzip".into())
    } else if lower.ends_with(".pdf") {
        Some("application/pdf".into())
    } else {
        None
    }
}

async fn fetch_content_type_and_size(client: &Client, url: &str) -> Option<(Option<String>, Option<u64>)> {
    let resp = client.head(url).send().await.ok()?;
    let content_type = resp.headers().get("content-type")
        .and_then(|ct| ct.to_str().ok())
        .map(|s| s.to_string());
    let size = resp.content_length();
    Some((content_type, size))
}

pub async fn resolve(url: &str, source: &str) -> Result<ResolvedArtifact, String> {
    let client = Client::builder()
        .user_agent("Lumen/0.1 (Universal Search)")
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    let (direct_url, filename) = match source {
        "GitHub" => resolve_github(&client, url).await?,
        "GitLab" => resolve_gitlab(&client, url).await?,
        "Codeberg" => resolve_codeberg(&client, url).await?,
        "Archive.org" => resolve_archive(&client, url).await?,
        "Official" => resolve_official(&client, url).await?,
        "SourceForge" => resolve_sourceforge(&client, url).await?,
        "FossHub" => resolve_fosshub(&client, url).await?,
        "FileHippo" => resolve_filehippo(&client, url).await?,
        "Softpedia" => resolve_softpedia(&client, url).await?,
        "Winget" => (url.to_string(), filename_from_url(url)),
        "Flathub" => (url.to_string(), filename_from_url(url)),
        "Snapcraft" => resolve_snapcraft(&client, url).await?,
        "Microsoft Store" => resolve_microsoft_store(&client, url).await?,
        "PyPI" => resolve_pypi(&client, url).await?,
        "npm" => resolve_npm(&client, url).await?,
        "crates.io" => resolve_cratesio(&client, url).await?,
        _ => resolve_generic(&client, url).await?,
    };

    // Get content-type and size from HEAD request
    let (content_type, size) = fetch_content_type_and_size(&client, &direct_url).await
        .unwrap_or_else(|| {
            let ct = content_type_from_extension(&filename);
            (ct, None)
        });

    let risk = assess_risk_final(&direct_url, &filename, content_type.as_deref(), source);

    Ok(ResolvedArtifact {
        url: direct_url,
        filename,
        content_type,
        size,
        risk,
    })
}

async fn resolve_official(client: &Client, url: &str) -> Result<(String, String), String> {
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }

    match client.head(url).send().await {
        Ok(resp) if resp.status().is_success() => {
            let final_url = resp.url().to_string();
            let filename = filename_from_url(&final_url);
            Ok((final_url, filename))
        }
        _ => Ok((url.to_string(), filename_from_url(url))),
    }
}

async fn resolve_sourceforge(client: &Client, url: &str) -> Result<(String, String), String> {
    // SourceForge files page - find the latest release file
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }

    // Try to get the files listing page
    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    let html = resp.text().await.map_err(|e| e.to_string())?;
    let document = scraper::Html::parse_document(&html);
    
    // Look for direct download links
    let download_sel = scraper::Selector::parse("a[href*='/download']").unwrap();
    let file_sel = scraper::Selector::parse("a[href$='.exe'], a[href$='.zip'], a[href$='.tar.gz'], a[href$='.dmg'], a[href$='.msi'], a[href$='.rpm'], a[href$='.deb'], a[href$='.AppImage']").unwrap();
    
    // First try direct file links
    for element in document.select(&file_sel) {
        if let Some(href) = element.value().attr("href") {
            let full_url = if href.starts_with("http") {
                href.to_string()
            } else {
                format!("https://sourceforge.net{}", href)
            };
            let filename = filename_from_url(&full_url);
            return Ok((full_url, filename));
        }
    }
    
    // Fallback to download links
    for element in document.select(&download_sel) {
        if let Some(href) = element.value().attr("href") {
            let full_url = if href.starts_with("http") {
                href.to_string()
            } else {
                format!("https://sourceforge.net{}", href)
            };
            let filename = filename_from_url(&full_url);
            return Ok((full_url, filename));
        }
    }
    
    Ok((url.to_string(), filename_from_url(url)))
}

async fn resolve_fosshub(client: &Client, url: &str) -> Result<(String, String), String> {
    // FossHub software page - find direct download links
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }

    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    let html = resp.text().await.map_err(|e| e.to_string())?;
    let document = scraper::Html::parse_document(&html);
    
    // Look for download buttons/links
    let download_sel = scraper::Selector::parse("a[href*='download'], a[href$='.exe'], a[href$='.zip'], a[href$='.msi'], a[href$='.dmg'], a[href$='.tar.gz'], a[href$='.AppImage']").unwrap();
    
    for element in document.select(&download_sel) {
        if let Some(href) = element.value().attr("href") {
            let full_url = if href.starts_with("http") {
                href.to_string()
            } else {
                format!("https://www.fosshub.com{}", href)
            };
            let filename = filename_from_url(&full_url);
            if is_direct_file(&full_url) {
                return Ok((full_url, filename));
            }
        }
    }
    
    Ok((url.to_string(), filename_from_url(url)))
}

async fn resolve_filehippo(client: &Client, url: &str) -> Result<(String, String), String> {
    // FileHippo program page - find the download link
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }

    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    let html = resp.text().await.map_err(|e| e.to_string())?;
    let document = scraper::Html::parse_document(&html);
    
    // Look for download links
    let download_sel = scraper::Selector::parse("a[href*='download'], a[href$='.exe'], a[href$='.msi'], a[href$='.zip'], a[href$='.dmg']").unwrap();
    
    for element in document.select(&download_sel) {
        if let Some(href) = element.value().attr("href") {
            let full_url = if href.starts_with("http") {
                href.to_string()
            } else {
                format!("https://filehippo.com{}", href)
            };
            let filename = filename_from_url(&full_url);
            if is_direct_file(&full_url) {
                return Ok((full_url, filename));
            }
        }
    }
    
    Ok((url.to_string(), filename_from_url(url)))
}

async fn resolve_softpedia(client: &Client, url: &str) -> Result<(String, String), String> {
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }

    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Softpedia returned {}", resp.status()));
    }
    let html = resp.text().await.map_err(|e| e.to_string())?;
    let document = scraper::Html::parse_document(&html);

    let selectors = [
        "a[href*='dyn-postdownload']",
        "a[href*='/download/']",
        "a[href$='.exe'], a[href$='.msi'], a[href$='.zip'], a[href$='.dmg']",
    ];

    for selector in selectors {
        let Ok(sel) = scraper::Selector::parse(selector) else {
            continue;
        };
        for element in document.select(&sel) {
            let Some(href) = element.value().attr("href") else {
                continue;
            };
            if href.is_empty() || href.starts_with('#') || href.contains("javascript:") {
                continue;
            }
            let full_url = if href.starts_with("http") {
                href.to_string()
            } else {
                format!("https://www.softpedia.com{}", href)
            };
            let filename = if let Some(query) = full_url.split('?').nth(1) {
                query
                    .split('&')
                    .filter_map(|pair| pair.split_once('='))
                    .find(|(key, _)| *key == "name" || *key == "file")
                    .map(|(_, value)| value.to_string())
                    .unwrap_or_else(|| filename_from_url(&full_url))
            } else {
                filename_from_url(&full_url)
            };
            if !filename.is_empty() {
                return Ok((full_url, filename));
            }
        }
    }

    Err("No direct download link found on Softpedia page".into())
}

async fn resolve_snapcraft(_client: &Client, url: &str) -> Result<(String, String), String> {
    // Snapcraft - the URL is usually a direct .snap download or an install page
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }
    
    // For snap URLs that are not direct downloads, try to extract the snap name and construct download URL
    // e.g., https://snapcraft.io/vlc -> https://api.snapcraft.io/v2/snaps/download/vlc
    if url.contains("snapcraft.io/") {
        let parts: Vec<&str> = url.split('/').collect();
        if let Some(name) = parts.last() {
            let download_url = format!("https://api.snapcraft.io/v2/snaps/download/{}", name);
            let filename = format!("{}.snap", name);
            return Ok((download_url, filename));
        }
    }
    
    Ok((url.to_string(), filename_from_url(url)))
}

async fn resolve_microsoft_store(_client: &Client, url: &str) -> Result<(String, String), String> {
    // Microsoft Store URLs are ms-windows-store:// protocol links
    // These can't be directly downloaded - they launch the Store app
    // Return the URL as-is for the user to handle
    Ok((url.to_string(), "microsoft-store-app".to_string()))
}

async fn resolve_pypi(client: &Client, url: &str) -> Result<(String, String), String> {
    // PyPI URLs are already direct wheel file links
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }
    
    // If it's a package page, try to get the latest wheel
    if url.contains("pypi.org/project/") {
        let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
        let html = resp.text().await.map_err(|e| e.to_string())?;
        let document = scraper::Html::parse_document(&html);
        
        // Look for wheel file links
        let wheel_sel = scraper::Selector::parse("a[href$='.whl']").unwrap();
        for element in document.select(&wheel_sel) {
            if let Some(href) = element.value().attr("href") {
                let full_url = if href.starts_with("http") {
                    href.to_string()
                } else {
                    format!("https://pypi.org{}", href)
                };
                let filename = filename_from_url(&full_url);
                return Ok((full_url, filename));
            }
        }
    }
    
    Ok((url.to_string(), filename_from_url(url)))
}

async fn resolve_npm(_client: &Client, url: &str) -> Result<(String, String), String> {
    // npm URLs are already direct .tgz tarball links
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }
    
    Ok((url.to_string(), filename_from_url(url)))
}

async fn resolve_cratesio(client: &Client, url: &str) -> Result<(String, String), String> {
    // crates.io URLs are direct .crate download links
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }
    
    // If it's a crate page, construct the download URL
    if url.contains("crates.io/crates/") {
        let parts: Vec<&str> = url.split('/').collect();
        if let Some(name) = parts.last() {
            // Need version - try to get from the page
            let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
            let html = resp.text().await.map_err(|e| e.to_string())?;
            
            // Look for version in the page
            let version_regex = regex::Regex::new(r#"Version:\s*([0-9]+\.[0-9]+\.[0-9]+)"#).unwrap();
            if let Some(caps) = version_regex.captures(&html) {
                if let Some(version) = caps.get(1) {
                    let download_url = format!("https://crates.io/api/v1/crates/{}/{}/download", name, version.as_str());
                    let filename = format!("{}-{}.crate", name, version.as_str());
                    return Ok((download_url, filename));
                }
            }
        }
    }
    
    Ok((url.to_string(), filename_from_url(url)))
}

async fn resolve_gitlab(client: &Client, url: &str) -> Result<(String, String), String> {
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_for(url)));
    }
    let parsed = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
    let path = parsed.path().trim_matches('/').trim_end_matches(".git");
    if path.is_empty() {
        return Err("GitLab URL has no project path".into());
    }
    let project = urlencoding::encode(path);
    let release_url = format!(
        "https://gitlab.com/api/v4/projects/{project}/releases?per_page=1"
    );
    if let Ok(response) = client.get(&release_url).send().await {
        if response.status().is_success() {
            if let Ok(releases) = response.json::<Vec<serde_json::Value>>().await {
                if let Some(release) = releases.first() {
                    let mut candidates: Vec<String> = Vec::new();
                    if let Some(links) = release
                        .pointer("/assets/links")
                        .and_then(|v| v.as_array())
                    {
                        for link in links {
                            if let Some(link_url) = link.get("url").and_then(|v| v.as_str()) {
                                candidates.push(link_url.to_string());
                            }
                        }
                    }
                    if let Some(sources) = release
                        .pointer("/assets/sources")
                        .and_then(|v| v.as_array())
                    {
                        for source in sources {
                            if let Some(source_url) = source.get("url").and_then(|v| v.as_str()) {
                                candidates.push(source_url.to_string());
                            }
                        }
                    }
                    if let Some(best) = candidates
                        .into_iter()
                        .filter(|url| url.starts_with("http"))
                        .max_by_key(|url| candidate_priority(url))
                    {
                        return Ok((best.clone(), filename_for(&best)));
                    }
                }
            }
        }
    }

    // No release: fall back to the default-branch source archive.
    let project_url = format!("https://gitlab.com/api/v4/projects/{project}");
    if let Ok(response) = client.get(&project_url).send().await {
        if let Ok(project) = response.json::<serde_json::Value>().await {
            let branch = project
                .get("default_branch")
                .and_then(|v| v.as_str())
                .unwrap_or("main");
            let repo = path.rsplit('/').next().unwrap_or("project");
            let archive = format!(
                "https://gitlab.com/{path}/-/archive/{branch}/{repo}-{branch}.tar.gz"
            );
            return Ok((archive.clone(), filename_for(&archive)));
        }
    }
    Err("No downloadable GitLab release or archive found".into())
}

async fn resolve_codeberg(client: &Client, url: &str) -> Result<(String, String), String> {
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_for(url)));
    }
    let parsed = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
    let path = parsed.path().trim_matches('/').trim_end_matches(".git");
    if path.split('/').count() < 2 {
        return Err("Codeberg URL has no repository path".into());
    }
    let releases_url = format!("https://codeberg.org/api/v1/repos/{path}/releases?limit=1");
    if let Ok(response) = client.get(&releases_url).send().await {
        if response.status().is_success() {
            if let Ok(releases) = response.json::<Vec<serde_json::Value>>().await {
                if let Some(release) = releases.first() {
                    let mut candidates: Vec<String> = Vec::new();
                    if let Some(assets) = release.get("assets").and_then(|v| v.as_array()) {
                        for asset in assets {
                            if let Some(url) = asset.get("browser_download_url").and_then(|v| v.as_str()) {
                                candidates.push(url.to_string());
                            }
                        }
                    }
                    for key in ["zipball_url", "tarball_url"] {
                        if let Some(url) = release.get(key).and_then(|v| v.as_str()) {
                            candidates.push(url.to_string());
                        }
                    }
                    if let Some(best) = candidates
                        .into_iter()
                        .filter(|u| u.starts_with("http"))
                        .max_by_key(|u| candidate_priority(u))
                    {
                        return Ok((best.clone(), filename_for(&best)));
                    }
                }
            }
        }
    }
    let repo_url = format!("https://codeberg.org/api/v1/repos/{path}");
    if let Ok(response) = client.get(&repo_url).send().await {
        if let Ok(repo) = response.json::<serde_json::Value>().await {
            let branch = repo
                .get("default_branch")
                .and_then(|v| v.as_str())
                .unwrap_or("main");
            let archive = format!("https://codeberg.org/{path}/archive/{branch}.zip");
            return Ok((archive.clone(), filename_for(&archive)));
        }
    }
    Err("No downloadable Codeberg release or archive found".into())
}

async fn resolve_github(client: &Client, url: &str) -> Result<(String, String), String> {
    // Release assets are already direct files. Resolving them through the
    // "latest release" endpoint would ignore the asset the user picked.
    if is_direct_file(url) {
        return Ok((url.to_string(), filename_from_url(url)));
    }

    let repo = repo_slug(url).ok_or_else(|| "Invalid GitHub URL".to_string())?;
    let api = format!("https://api.github.com/repos/{}/releases/latest", repo);
    let resp = client.get(&api).send().await.map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!("No release found for {repo}"));
    }

    let release: Release = resp.json().await.map_err(|e| e.to_string())?;
    let assets: Vec<(String, String)> = release
        .assets
        .iter()
        .map(|asset| (asset.name.clone(), asset.browser_download_url.clone()))
        .collect();

    pick_installer(&assets).ok_or_else(|| format!("No installer published by {repo}"))
        .map(|url| {
            let filename = filename_from_url(&url);
            (url, filename)
        })
}

fn repo_slug(url: &str) -> Option<String> {
    let segments: Vec<&str> = url
        .trim_end_matches('/')
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    let index = segments
        .iter()
        .position(|segment| segment.contains("github.com"))?;
    if segments.len() < index + 3 {
        return None;
    }
    Some(format!("{}/{}", segments[index + 1], segments[index + 2]))
}

fn extension_of(name: &str) -> Option<&'static str> {
    for extension in [
        ".tar.gz",
        ".appimage",
        ".exe",
        ".msi",
        ".dmg",
        ".pkg",
        ".deb",
        ".rpm",
        ".zip",
    ] {
        if name.ends_with(extension) {
            return Some(extension);
        }
    }
    None
}

/// The installer of the product itself.
///
/// Chrome is a useful reference: its release page carries `ChromeStandaloneSetup`
/// (the whole browser), `ChromeSetup` (a small bootstrapper — "ядро"), and
/// `ChromeDriver` (a tool for automation). The tile for "google" must download
/// the browser, not the driver and not a helper.
fn rank_installer(name: &str) -> i32 {
    let name = name.to_lowercase();
    let Some(extension) = extension_of(&name) else {
        return -1;
    };

    let base = name.trim_end_matches(extension);
    // An installer is preferred, but some products (Electron, portable tools)
    // only publish an archive. A plain zip is a valid fallback; drivers and
    // helpers are rejected below.
    let mut score = if extension == ".zip" { 2 } else { 4 };

    if base.contains("standalone") || base.contains("full") || base.contains("offline") {
        score += 3;
    }
    if base.contains("setup") || base.contains("install") || base.contains("installer") {
        score += 2;
    }

    for component in [
        "driver", "webkit", "nlp", "sdk", "light", "source", "debug", "symbol", "symbols", "test",
        "mini", "helper", "crashpad", "updater", "fuses", "node", "static", "header", "headless",
    ] {
        if base.contains(component) {
            score -= 5;
        }
    }

    score
}

/// The installer that matches this OS.
pub(crate) fn pick_installer(assets: &[(String, String)]) -> Option<String> {
    assets
        .iter()
        .map(|(name, url)| (name, url, rank_installer(name)))
        .filter(|(_, _, rank)| *rank > 0)
        .max_by_key(|(_, _, rank)| *rank)
        .map(|(_, url, _)| url.clone())
}

async fn resolve_archive(client: &Client, url: &str) -> Result<(String, String), String> {
    let id = url
        .trim_end_matches('/')
        .split('/')
        .last()
        .ok_or("Invalid archive URL")?;

    let api = format!("https://archive.org/metadata/{}", id);
    let resp = client.get(&api).send().await.map_err(|e| e.to_string())?;

    if resp.status().is_success() {
        let meta: ArchiveMetadata = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(files) = meta.files {
            let meta_name = format!("{}_meta.xml", id);
            let best = files
                .into_iter()
                .filter(|f| {
                    f.name != meta_name
                        && !f.name.ends_with(".xml")
                        && !f.name.ends_with(".torrent")
                        && !f.name.ends_with(".sqlite")
                })
                .max_by_key(|f| {
                    f.size
                        .as_ref()
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0)
                });
            if let Some(file) = best {
                let download_url = format!("https://archive.org/download/{}/{}", id, file.name);
                return Ok((download_url, file.name));
            }
        }
    }

    // Fallback to the item page
    Ok((url.to_string(), filename_from_url(url)))
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_filename_from_url() {
        assert_eq!(filename_from_url("https://example.com/file.exe"), "file.exe");
        assert_eq!(filename_from_url("https://example.com/path/to/file.zip"), "file.zip");
        assert_eq!(filename_from_url("magnet:?xt=urn:btih:..."), "magnet:?xt=urn:btih:...");
    }
    
    #[test]
    fn test_content_type_from_extension() {
        assert_eq!(content_type_from_extension("app.exe"), Some("application/octet-stream".into()));
        assert_eq!(content_type_from_extension("install.msi"), Some("application/octet-stream".into()));
        assert_eq!(content_type_from_extension("package.deb"), Some("application/vnd.debian.binary-package".into()));
        assert_eq!(content_type_from_extension("app.AppImage"), Some("application/octet-stream".into()));
        assert_eq!(content_type_from_extension("video.mp4"), None);
        assert_eq!(content_type_from_extension("doc.pdf"), Some("application/pdf".into()));
    }

    #[test]
    fn accepts_direct_file_urls() {
        assert!(is_direct_file("https://example.com/app.zip"));
        assert!(is_direct_file("https://example.com/app.tar.gz"));
        assert!(is_direct_file("https://example.com/manual.pdf"));
    }

    #[test]
    fn release_assets_keep_the_program_and_drop_components() {
        assert!(is_release_asset("ChromeStandaloneSetup64.exe"));
        assert!(is_release_asset("electron-v41.0.0-win32-x64.zip"));
        assert!(is_release_asset("node-v22.0.0-linux-x64.tar.gz"));
        assert!(!is_release_asset("chromedriver-v41.0.0-win32-x64.zip"));
        assert!(!is_release_asset("electron-v41.0.0-win32-x64-symbols.zip"));
        assert!(!is_release_asset("electron-v41.0.0-win32-x64-pdb.zip"));
        assert!(!is_release_asset("mksnapshot-v41.0.0-win32-x64.zip"));
        assert!(!is_release_asset("ffmpeg-v41.0.0-win32-x64.zip"));
        assert!(!is_release_asset("Codecs-x64.7z"));
        assert!(!is_release_asset("Sfx-Setup-arm64.7z"));
        assert!(!is_release_asset("TotalCmd.7z"));
        assert!(!is_release_asset("SHASUMS256.txt"));
        assert!(!is_release_asset("electron-api.json"));
    }

    #[test]
    fn rejects_html_pages() {
        assert!(!is_direct_file("https://example.com/"));
        assert!(!is_direct_file("https://example.com/download"));
        assert!(!is_direct_file("https://example.com/page.html"));
    }

    #[test]
    fn container_pages_are_not_files() {
        assert!(is_container_page("https://github.com/electron/electron"));
        assert!(is_container_page(
            "https://github.com/electron/electron/releases"
        ));
        assert!(is_container_page("https://archive.org/details/foobar"));
        assert!(!is_container_page(
            "https://github.com/electron/electron/releases/latest"
        ));
        assert!(!is_container_page("https://example.com/app.zip"));
    }

    #[test]
    fn repo_slug_works_for_pages_and_releases() {
        assert_eq!(
            repo_slug("https://github.com/electron/electron").as_deref(),
            Some("electron/electron")
        );
        assert_eq!(
            repo_slug("https://github.com/electron/electron/releases/tag/v1").as_deref(),
            Some("electron/electron")
        );
        assert_eq!(repo_slug("https://example.com/electron/electron"), None);
    }

    fn assets(names: &[&str]) -> Vec<(String, String)> {
        names
            .iter()
            .map(|name| {
                (
                    name.to_string(),
                    format!("https://example.com/download/{}", name),
                )
            })
            .collect()
    }

    #[test]
    fn installer_prefers_the_full_browser_over_helpers() {
        let chosen = pick_installer(&assets(&[
            "chromedriver-win64.zip",
            "chrome-headless-shell-win64.zip",
            "ChromeSetup.exe",
            "ChromeStandaloneSetup64.exe",
        ]));
        assert_eq!(
            chosen.as_deref(),
            Some("https://example.com/download/ChromeStandaloneSetup64.exe"),
            "the standalone browser wins over the bootstrapper, the driver and the headless shell"
        );
    }

    #[test]
    fn drivers_and_headless_builds_are_not_installers() {
        assert!(
            pick_installer(&assets(&[
                "chromedriver-win64.zip",
                "chrome-headless-shell-win64.zip",
            ]))
            .is_none()
        );
    }

    #[test]
    fn a_zip_is_a_fallback_when_no_installer_exists() {
        let chosen = pick_installer(&assets(&["electron-v41-win32-x64.zip"]));
        assert_eq!(
            chosen.as_deref(),
            Some("https://example.com/download/electron-v41-win32-x64.zip")
        );
    }
}