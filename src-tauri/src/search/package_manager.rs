use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

pub struct PackageManagerProvider;

#[derive(Deserialize)]
struct WingetSearchResponse {
    #[serde(default)]
    results: Vec<WingetPackage>,
}

#[derive(Deserialize)]
struct WingetPackage {
    #[serde(rename = "PackageIdentifier")]
    identifier: String,
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Version")]
    version: String,
    #[serde(rename = "Publisher")]
    publisher: String,
    #[serde(rename = "Installer")]
    installer: Option<WingetInstaller>,
}

#[derive(Deserialize)]
struct WingetInstaller {
    #[serde(rename = "InstallerUrl")]
    url: String,
    #[serde(rename = "InstallerSha256")]
    sha256: String,
    #[serde(rename = "Architecture")]
    architecture: String,
    #[serde(rename = "InstallerType")]
    installer_type: String,
}

#[derive(Deserialize)]
struct ScoopBucket {
    #[serde(default)]
    versions: Vec<String>,
}

#[derive(Deserialize)]
struct ChocolateyPackage {
    id: String,
    title: String,
    version: String,
    description: String,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    package_source_url: String,
}

#[derive(Deserialize)]
struct FlatpakApp {
    #[serde(rename = "flatpakRef")]
    flatpak_ref: String,
    name: String,
    summary: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    branch: String,
    #[serde(default)]
    arch: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    download_url: String,
}

impl PackageManagerProvider {
    async fn search_winget(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // winget search via REST API (uses Microsoft Store catalog)
        // Alternative: use winget export + parse, or query the Microsoft Store API directly
        let url = format!(
            "https://winget-pkgs.net/api/v1/search?q={}",
            urlencoding::encode(query)
        );

        let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        let data: WingetSearchResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        for pkg in data.results.into_iter().take(10) {
            if let Some(installer) = pkg.installer {
                // Only return direct download links (MSI, EXE, MSIX)
                let url_lower = installer.url.to_lowercase();
                if url_lower.ends_with(".msi")
                    || url_lower.ends_with(".exe")
                    || url_lower.ends_with(".msix")
                    || url_lower.ends_with(".appx")
                {
                    let title = if pkg.name.is_empty() {
                        pkg.identifier.clone()
                    } else {
                        pkg.name.clone()
                    };

                    results.push(SearchResult {
                        id: format!("winget-{}", pkg.identifier),
                        title,
                        url: installer.url,
                        source: "winget".into(),
                        category: "app".into(),
                        size: None,
                        seeders: None,
                        risk: "safe".into(),
                        description: Some(format!("{} v{} (by {})", pkg.publisher, pkg.version, pkg.identifier)),
                        thumbnail: None,
                        score: 0.0,
                        trust: TrustLevel::Official,
                        fork: false,
                        rating: 4,
                    });
                }
            }
        }

        Ok(results)
    }

    async fn search_scoop(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // Scoop buckets are GitHub repos - we can search the main bucket
        // Use the GitHub API to search scoop buckets
        let url = format!(
            "https://api.github.com/search/repositories?q={}+in%3Aname+topic%3Ascoop-bucket&sort=stars&order=desc&per_page=10",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        #[derive(Deserialize)]
        struct GhSearchResponse {
            items: Vec<GhRepo>,
        }
        #[derive(Deserialize)]
        struct GhRepo {
            full_name: String,
            html_url: String,
            description: Option<String>,
            stargazers_count: u64,
        }

        let data: GhSearchResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        for repo in data.items.into_iter().take(5) {
            // For simplicity, we'll return the bucket link as a source
            // The resolver can handle GitHub release pages
            let _manifest_url = format!(
                "https://raw.githubusercontent.com/{}/master/bucket/{}.json",
                repo.full_name,
                query.to_lowercase().replace(' ', "-")
            );
            results.push(SearchResult {
                id: format!("scoop-{}", repo.full_name),
                title: query.to_string(),
                url: repo.html_url,
                source: "Scoop".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: Some(format!("Scoop bucket: {} · ★ {}", repo.full_name, repo.stargazers_count)),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Verified,
                fork: false,
                rating: 3,
            });
        }

        Ok(results)
    }

    async fn search_chocolatey(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://community.chocolatey.org/api/v2/Search()?$filter=substringof('{}',Id)&$top=10&$orderby=DownloadCount%20desc",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        #[derive(Deserialize)]
        struct ChocolateyResponse {
            #[serde(rename = "d")]
            packages: Vec<ChocolateyPackage>,
        }

        let data: ChocolateyResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        for pkg in data.packages.into_iter().take(10) {
            // Chocolatey packages are installed via choco, but we can link to the package page
            // The package_source_url often contains the download URL
            let download_url = if pkg.package_source_url.starts_with("http") {
                pkg.package_source_url
            } else {
                format!("https://community.chocolatey.org/packages/{}/{}", pkg.id, pkg.version)
            };

            results.push(SearchResult {
                id: format!("choco-{}", pkg.id),
                title: pkg.title.clone(),
                url: download_url,
                source: "Chocolatey".into(),
                category: "app".into(),
                size: None,
                seeders: None,
                risk: "safe".into(),
                description: Some(format!("{} v{} · downloads", pkg.version, pkg.downloads)),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Verified,
                fork: false,
                rating: 3,
            });
        }

        Ok(results)
    }

    async fn search_flatpak(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        // Flathub API
        let url = format!(
            "https://flathub.org/api/v2/apps?search={}&limit=10",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        let apps: Vec<FlatpakApp> = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        for app in apps.into_iter().take(10) {
            let flatpak_ref = app.flatpak_ref.clone();
            // For Flatpak, we return the flatpakref URL which can be used to install
            let ref_url = if flatpak_ref.starts_with("http") {
                flatpak_ref.clone()
            } else {
                format!("https://flathub.org/apps/{}", flatpak_ref)
            };

            results.push(SearchResult {
                id: format!("flatpak-{}", flatpak_ref),
                title: app.name,
                url: ref_url,
                source: "Flatpak".into(),
                category: "app".into(),
                size: if app.size > 0 { Some(app.size) } else { None },
                seeders: None,
                risk: "safe".into(),
                description: Some(format!("Flatpak · {} · {}", app.branch, app.summary)),
                thumbnail: None,
                score: 0.0,
                trust: TrustLevel::Verified,
                fork: false,
                rating: 3,
            });
        }

        Ok(results)
    }
}

#[async_trait]
impl SearchProvider for PackageManagerProvider {
    fn name(&self) -> &str {
        "Package Managers"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let mut all_results = Vec::new();

        // Search all package managers in parallel
        let (winget_res, scoop_res, choco_res, flatpak_res) = tokio::join!(
            self.search_winget(query, client),
            self.search_scoop(query, client),
            self.search_chocolatey(query, client),
            self.search_flatpak(query, client)
        );

        if let Ok(res) = winget_res {
            all_results.extend(res);
        }
        if let Ok(res) = scoop_res {
            all_results.extend(res);
        }
        if let Ok(res) = choco_res {
            all_results.extend(res);
        }
        if let Ok(res) = flatpak_res {
            all_results.extend(res);
        }

        // Limit total results
        all_results.truncate(20);
        Ok(all_results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_winget_search() {
        let provider = PackageManagerProvider;
        let client = Client::new();
        let results = provider.search_winget("firefox", &client).await.unwrap();
        println!("winget results: {:?}", results);
        assert!(!results.is_empty());
    }

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_chocolatey_search() {
        let provider = PackageManagerProvider;
        let client = Client::new();
        let results = provider.search_chocolatey("7zip", &client).await.unwrap();
        println!("chocolatey results: {:?}", results);
        assert!(!results.is_empty());
    }

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_flatpak_search() {
        let provider = PackageManagerProvider;
        let client = Client::new();
        let results = provider.search_flatpak("vlc", &client).await.unwrap();
        println!("flatpak results: {:?}", results);
        assert!(!results.is_empty());
    }
}