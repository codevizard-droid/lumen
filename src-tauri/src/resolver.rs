use reqwest::Client;
use serde::Deserialize;

#[derive(Deserialize)]
struct Release {
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct RepoInfo {
    default_branch: String,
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
        .user_agent("Lumen/0.1 (Universal Search)")
        .build()
        .map_err(|e| e.to_string())?;

    match source {
        "GitHub" => resolve_github(&client, url).await,
        "Archive.org" => resolve_archive(&client, url).await,
        _ => Ok(url.to_string()),
    }
}

async fn resolve_github(client: &Client, url: &str) -> Result<String, String> {
    let parts: Vec<&str> = url.trim_end_matches('/').split('/').collect();
    if parts.len() < 5 {
        return Err("Invalid GitHub URL".into());
    }
    let repo = format!("{}/{}", parts[3], parts[4]);

    let api = format!("https://api.github.com/repos/{}/releases/latest", repo);
    let resp = client
        .get(&api)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if resp.status().is_success() {
        let release: Release = resp.json().await.map_err(|e| e.to_string())?;
        let os = std::env::consts::OS;
        let preferred: &[&str] = match os {
            "windows" => &[".exe", ".msi", ".zip"],
            "linux" => &[".appimage", ".deb", ".rpm", ".tar.gz", ".zip"],
            "macos" => &[".dmg", ".pkg", ".zip"],
            _ => &[".zip"],
        };

        for ext in preferred {
            if let Some(asset) = release
                .assets
                .iter()
                .find(|a| a.name.to_lowercase().ends_with(ext))
            {
                return Ok(asset.browser_download_url.clone());
            }
        }
        if let Some(asset) = release.assets.first() {
            return Ok(asset.browser_download_url.clone());
        }
    }

    // Fallback: download the default branch as a zip archive.
    let repo_api = format!("https://api.github.com/repos/{}", repo);
    if let Ok(resp) = client
        .get(&repo_api)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(info) = resp.json::<RepoInfo>().await {
                return Ok(format!(
                    "https://github.com/{}/archive/refs/heads/{}.zip",
                    repo, info.default_branch
                ));
            }
        }
    }

    Ok(format!(
        "https://github.com/{}/archive/refs/heads/main.zip",
        repo
    ))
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

    Ok(url.to_string())
}
