use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;
use urlencoding;

pub struct PyPIProvider;

#[derive(Deserialize, Default)]
struct PyPIResponse {
    #[serde(default)]
    projects: Vec<PyPIProject>,
}

#[derive(Deserialize, Default)]
struct PyPIProject {
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    urls: Vec<PyPIUrl>,
}

#[derive(Deserialize, Default)]
struct PyPIUrl {
    #[serde(default)]
    url: String,
    #[serde(default)]
    packagetype: String,
    #[serde(default)]
    python_version: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    filename: String,
}

#[async_trait]
impl SearchProvider for PyPIProvider {
    fn name(&self) -> &str {
        "PyPI"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://pypi.org/search/?q={}&page=1",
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

        // PyPI search returns HTML, use the JSON API instead
        let api_url = format!(
            "https://pypi.org/search/?q={}&page=1&format=json",
            urlencoding::encode(query)
        );

        let resp = client
            .get(&api_url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        #[derive(Deserialize)]
        struct PyPISearchResponse {
            #[serde(default)]
            projects: Vec<PyPISearchProject>,
        }

        #[derive(Deserialize)]
        struct PyPISearchProject {
            name: String,
            #[serde(default)]
            version: String,
            #[serde(default)]
            summary: String,
        }

        let data: PyPISearchResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        
        for project in data.projects.into_iter().take(15) {
            // Get release files for this package
            let release_url = format!("https://pypi.org/pypi/{}/json", project.name);
            
            if let Ok(resp) = client.get(&release_url).send().await {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        if let Some(releases) = json.get("releases").and_then(|r| r.as_object()) {
                            // Get the latest version's wheel files
                            if let Some(latest_version) = json.get("info").and_then(|i| i.get("version")).and_then(|v| v.as_str()) {
                                if let Some(files) = releases.get(latest_version).and_then(|f| f.as_array()) {
                                    for file in files.iter().take(5) {
                                        if let (Some(url), Some(packagetype), Some(filename), Some(size)) = (
                                            file.get("url").and_then(|u| u.as_str()),
                                            file.get("packagetype").and_then(|p| p.as_str()),
                                            file.get("filename").and_then(|f| f.as_str()),
                                            file.get("size").and_then(|s| s.as_u64()),
                                        ) {
                                            // Only return wheel files (binary distributions)
                                            if packagetype == "bdist_wheel" {
                                                let desc = format!(
                                                    "Python wheel · {} · v{} · {} · {} KB",
                                                    filename,
                                                    latest_version,
                                                    packagetype,
                                                    size / 1024
                                                );

                                                results.push(SearchResult {
                                                    id: format!("pypi-{}-{}", project.name, filename),
                                                    title: project.name.clone(),
                                                    url: url.to_string(),
                                                    source: "PyPI".into(),
                                                    category: "app".into(),
                                                    size: Some(size),
                                                    seeders: None,
                                                    risk: "safe".into(),
                                                    description: Some(desc),
                                                    thumbnail: None,
                                                    score: 0.0,
                                                    trust: TrustLevel::Official,
                                                    fork: false,
                                                    rating: 4,
                                                });
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        results.truncate(20);
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_pypi_search() {
        let provider = PyPIProvider;
        let client = Client::new();
        let results = provider.search("requests", &client).await.unwrap();
        println!("PyPI results: {:?}", results);
        assert!(!results.is_empty());
    }
}