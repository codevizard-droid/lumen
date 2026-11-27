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

pub async fn resolve(url: &str, source: &str) -> Result<String, String> {
    let client = Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
        )
        .build()
        .map_err(|e| e.to_string())?;

    match source {
        "GitHub" => resolve_github(&client, url).await,
        "Archive.org" => resolve_archive(&client, url).await,
        "Official" => resolve_official(&client, url).await,
        _ => {
            if is_direct_file(url) {
                Ok(url.to_string())
            } else {
                Err(format!("'{url}' is a page, not a file"))
            }
        }
    }
}

/// Vendor endpoints are sometimes redirects (`download.mozilla.org/?...`).
/// Following the redirect here gives the downloader the real file name, so the
/// saved file keeps its `.exe` extension. A failed HEAD is not fatal: the
/// downloader follows redirects by itself.
async fn resolve_official(client: &Client, url: &str) -> Result<String, String> {
    if is_direct_file(url) {
        return Ok(url.to_string());
    }

    match client.head(url).send().await {
        Ok(resp) if resp.status().is_success() => Ok(resp.url().to_string()),
        _ => Ok(url.to_string()),
    }
}

async fn resolve_github(client: &Client, url: &str) -> Result<String, String> {
    // Release assets are already direct files. Resolving them through the
    // "latest release" endpoint would ignore the asset the user picked.
    if is_direct_file(url) {
        return Ok(url.to_string());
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

async fn resolve_archive(client: &Client, url: &str) -> Result<String, String> {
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
                return Ok(format!("https://archive.org/download/{}/{}", id, file.name));
            }
        }
    }

    Err(format!("Archive item {id} has no files"))
}

#[cfg(test)]
mod tests {
    use super::*;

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
