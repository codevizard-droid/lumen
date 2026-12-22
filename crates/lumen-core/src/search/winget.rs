// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::SearchProvider;
use crate::models::{SearchResult, TrustLevel};
use crate::security::assess_risk_provisional;
use async_trait::async_trait;
use futures_util::future::join_all;
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashSet;

pub struct WingetProvider;

const MAX_PACKAGES: usize = 4;

#[derive(Deserialize)]
struct WingetSearchResponse {
    #[serde(rename = "Data", default)]
    packages: Vec<WingetSearchPackage>,
}

#[derive(Deserialize)]
struct WingetSearchPackage {
    #[serde(rename = "PackageIdentifier")]
    identifier: String,
    #[serde(rename = "PackageName")]
    name: String,
    #[serde(rename = "Publisher")]
    publisher: String,
    #[serde(rename = "Versions", default)]
    versions: Vec<WingetVersion>,
}

#[derive(Deserialize)]
struct WingetVersion {
    #[serde(rename = "PackageVersion")]
    version: String,
}

/// Path of the installer manifest inside `microsoft/winget-pkgs`.
///
/// The manifest tree mirrors the package identifier as folders, with the
/// first character of the identifier doubled as a top-level bucket:
/// `Mozilla.Firefox` → `m/Mozilla/Firefox/<version>/Mozilla.Firefox.installer.yaml`.
fn manifest_url(identifier: &str, version: &str) -> String {
    let bucket = identifier
        .chars()
        .next()
        .map(|c| c.to_lowercase().to_string())
        .unwrap_or_default();
    let folders = identifier
        .split('.')
        .map(|segment| urlencoding::encode(segment).into_owned())
        .collect::<Vec<_>>()
        .join("/");
    format!(
        "https://raw.githubusercontent.com/microsoft/winget-pkgs/master/manifests/{bucket}/{folders}/{version}/{id}.installer.yaml",
        version = urlencoding::encode(version),
        id = urlencoding::encode(identifier),
    )
}

/// Latest version from the WinGet REST response. The catalog usually returns
/// versions newest-first, but sort defensively by numeric segments.
fn latest_version(package: &WingetSearchPackage) -> Option<&str> {
    let mut versions: Vec<&str> = package
        .versions
        .iter()
        .map(|v| v.version.as_str())
        .filter(|v| !v.trim().is_empty())
        .collect();
    versions.sort_by(|a, b| compare_versions(a, b));
    versions.pop()
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    let parse = |value: &str| -> Vec<(u64, String)> {
        value
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|part| !part.is_empty())
            .map(|part| match part.parse::<u64>() {
                Ok(number) => (number, String::new()),
                Err(_) => (0, part.to_lowercase()),
            })
            .collect()
    };

    parse(a).cmp(&parse(b)).then_with(|| {
        if a.is_empty() {
            Ordering::Less
        } else if b.is_empty() {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    })
}

/// Parse `InstallerUrl` / `Architecture` pairs out of a winget installer
/// manifest. The manifest is YAML, but the two fields are flat enough that a
/// line scanner is reliable and avoids pulling in a YAML dependency.
fn parse_installers(yaml: &str) -> Vec<(String, String)> {
    let mut installers = Vec::new();
    let mut in_installers = false;
    let mut current_url: Option<String> = None;
    let mut current_arch = String::new();

    let flush = |url: &mut Option<String>,
                 arch: &mut String,
                 out: &mut Vec<(String, String)>| {
        if let Some(value) = url.take() {
            let value = value.trim().trim_matches('"').trim_matches('\'').to_string();
            if !value.is_empty() {
                out.push((value, std::mem::take(arch)));
            }
        }
    };

    for raw_line in yaml.lines() {
        let line = raw_line.trim_end();
        let trimmed = line.trim();

        if !in_installers {
            if trimmed == "Installers:" {
                in_installers = true;
            }
            continue;
        }

        // A top-level key ends the Installers list.
        if !line.starts_with(' ') && !line.starts_with('-') && !trimmed.is_empty() {
            break;
        }

        if trimmed.starts_with("- ") {
            flush(&mut current_url, &mut current_arch, &mut installers);
        }

        let body = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        if let Some((key, value)) = body.split_once(':') {
            let value = value.trim().trim_matches('"').trim_matches('\'');
            match key.trim() {
                "Architecture" => current_arch = value.to_string(),
                "InstallerUrl" => current_url = Some(value.to_string()),
                _ => {}
            }
        }
    }

    flush(&mut current_url, &mut current_arch, &mut installers);
    installers
}

fn is_installer_file(url: &str) -> bool {
    let lower = url.split('?').next().unwrap_or(url).to_lowercase();
    [
        ".exe", ".msi", ".msix", ".msixbundle", ".appx", ".appxbundle",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

fn file_name(url: &str) -> String {
    let path = url.split('?').next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or(url);
    urlencoding::decode(name)
        .map(|s| s.into_owned())
        .unwrap_or_else(|_| name.to_string())
}

async fn fetch_manifest(client: &Client, url: &str) -> Option<String> {
    let resp = client
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    resp.text().await.ok()
}

#[async_trait]
impl SearchProvider for WingetProvider {
    fn name(&self) -> &str {
        "Winget"
    }

    async fn search(&self, query: &str, client: &Client) -> Result<Vec<SearchResult>, String> {
        let url = format!(
            "https://nexus.funish.net/api/winget/manifestSearch?query={}&matchType=Substring&maximumResults=8",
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

        let data: WingetSearchResponse = resp.json().await.map_err(|e| e.to_string())?;

        let packages: Vec<(WingetSearchPackage, String)> = data
            .packages
            .into_iter()
            .filter_map(|package| {
                let version = latest_version(&package)?.to_string();
                Some((package, version))
            })
            .take(MAX_PACKAGES)
            .collect();

        let manifest_urls: Vec<String> = packages
            .iter()
            .map(|(package, version)| manifest_url(&package.identifier, version))
            .collect();
        let manifests = join_all(
            manifest_urls
                .iter()
                .map(|url| fetch_manifest(client, url)),
        )
        .await;

        let mut results = Vec::new();
        let mut seen_urls = HashSet::new();

        for ((package, version), manifest) in packages.into_iter().zip(manifests) {
            let Some(yaml) = manifest else { continue };
            let installers = parse_installers(&yaml);
            let title = if package.name.trim().is_empty() {
                package.identifier.clone()
            } else {
                package.name.clone()
            };

            for (installer_url, arch) in installers {
                if !is_installer_file(&installer_url) || !seen_urls.insert(installer_url.clone()) {
                    continue;
                }

                let filename = file_name(&installer_url);
                let risk = assess_risk_provisional(&filename, &installer_url, "Winget");
                let mut description = format!(
                    "{} · v{}",
                    filename, version
                );
                if !arch.is_empty() {
                    description.push_str(&format!(" · {arch}"));
                }
                if !package.publisher.trim().is_empty() {
                    description.push_str(&format!(" · {}", package.publisher.trim()));
                }

                results.push(SearchResult {
                    id: format!("winget-{}-{}", package.identifier, filename),
                    title: title.clone(),
                    url: installer_url,
                    source: "Winget".into(),
                    category: "app".into(),
                    size: None,
                    seeders: None,
                    risk,
                    description: Some(description),
                    thumbnail: None,
                    score: 0.0,
                    trust: TrustLevel::Official,
                    fork: false,
                    rating: 5,
                });
            }
        }

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_path_follows_the_winget_tree() {
        assert_eq!(
            manifest_url("Mozilla.Firefox", "162.0"),
            "https://raw.githubusercontent.com/microsoft/winget-pkgs/master/manifests/m/Mozilla/Firefox/162.0/Mozilla.Firefox.installer.yaml"
        );
        assert_eq!(
            manifest_url("Microsoft.VisualStudio.2022.Community", "17.10.3"),
            "https://raw.githubusercontent.com/microsoft/winget-pkgs/master/manifests/m/Microsoft/VisualStudio/2022/Community/17.10.3/Microsoft.VisualStudio.2022.Community.installer.yaml"
        );
    }

    #[test]
    fn parses_installer_entries_and_architecture() {
        let yaml = r#"PackageIdentifier: Mozilla.Firefox
Installers:
- Architecture: x86
  InstallerType: nullsoft
  InstallerUrl: https://example.com/Firefox%20Setup%20162.0.exe
- Architecture: x64
  InstallerUrl: https://example.com/Firefox%20Setup%20162.0-x64.exe
  InstallerSha256: ABC
ManifestType: installer
"#;
        let parsed = parse_installers(yaml);
        assert_eq!(
            parsed,
            vec![
                (
                    "https://example.com/Firefox%20Setup%20162.0.exe".to_string(),
                    "x86".to_string()
                ),
                (
                    "https://example.com/Firefox%20Setup%20162.0-x64.exe".to_string(),
                    "x64".to_string()
                ),
            ]
        );
    }

    #[test]
    fn picks_the_newest_version() {
        let package = WingetSearchPackage {
            identifier: "Test.App".into(),
            name: "Test".into(),
            publisher: "Test".into(),
            versions: vec![
                WingetVersion { version: "1.9.0".into() },
                WingetVersion { version: "1.10.2".into() },
                WingetVersion { version: "1.2.0".into() },
            ],
        };
        assert_eq!(latest_version(&package), Some("1.10.2"));
    }

    #[tokio::test]
    #[ignore = "hits the network"]
    async fn test_winget_search() {
        let provider = WingetProvider;
        let client = Client::new();
        let results = provider.search("firefox", &client).await.unwrap();
        assert!(!results.is_empty());
        assert!(results.iter().any(|r| r.url.starts_with("https://")));
    }
}
