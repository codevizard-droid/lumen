// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Installed software inventory.
//!
//! Read-only scan of the software installed on this system: packages from the
//! distribution package managers and Flatpak/Snap on Linux, and desktop
//! programs from the Uninstall registry keys on Windows.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::process::Stdio;
use std::time::Duration;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: String,
    pub id: String,
    pub version: String,
    pub source: String,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InventoryResult {
    pub apps: Vec<InstalledApp>,
    pub sources_checked: Vec<String>,
    pub warnings: Vec<String>,
}

struct CmdOutput {
    stdout: String,
    success: bool,
}

async fn run_capture(program: &str, args: &[&str]) -> Result<CmdOutput, String> {
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    match tokio::time::timeout(COMMAND_TIMEOUT, command.output()).await {
        Ok(Ok(output)) => Ok(CmdOutput {
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            success: output.status.success(),
        }),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("timeout".to_string()),
    }
}

fn binary_exists(name: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };

    let candidates: Vec<String> = if cfg!(target_os = "windows") {
        let exts = std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
        let mut names = vec![name.to_string()];
        for ext in exts.split(';').filter(|e| !e.is_empty()) {
            names.push(format!("{name}{}", ext.to_lowercase()));
        }
        names
    } else {
        vec![name.to_string()]
    };

    std::env::split_paths(&path_var).any(|dir| {
        candidates.iter().any(|candidate| {
            let path = dir.join(candidate);
            path.is_file()
        })
    })
}

/// Parse `pacman -Q` lines (`name version`). Packages present in the foreign
/// package set (`pacman -Qm`) are marked as AUR.
fn parse_pacman_list(output: &str, foreign: &HashSet<String>) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let Some(version) = parts.next() else {
            continue;
        };
        let source = if foreign.contains(name) { "AUR" } else { "pacman" };
        apps.push(InstalledApp {
            name: name.to_string(),
            id: name.to_string(),
            version: version.to_string(),
            source: source.to_string(),
            publisher: None,
            install_location: None,
        });
    }
    apps
}

/// Parse `dpkg-query -W -f=${binary:Package}\t${Version}\n`.
fn parse_dpkg_list(output: &str) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((name, version)) = line.split_once('\t') else {
            continue;
        };
        let name = name.trim();
        let version = version.trim();
        if name.is_empty() {
            continue;
        }
        apps.push(InstalledApp {
            name: name.to_string(),
            id: name.to_string(),
            version: if version.is_empty() { "—".to_string() } else { version.to_string() },
            source: "DPKG".to_string(),
            publisher: None,
            install_location: None,
        });
    }
    apps
}

/// Parse `rpm -qa --qf "%{NAME}\t%{VERSION}-%{RELEASE}\n"`.
fn parse_rpm_list(output: &str) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((name, version)) = line.split_once('\t') else {
            continue;
        };
        let name = name.trim();
        let version = version.trim();
        if name.is_empty() {
            continue;
        }
        apps.push(InstalledApp {
            name: name.to_string(),
            id: name.to_string(),
            version: if version.is_empty() { "—".to_string() } else { version.to_string() },
            source: "RPM".to_string(),
            publisher: None,
            install_location: None,
        });
    }
    apps
}

/// Parse `flatpak list --app --columns=application,name,version`.
fn parse_flatpak_list(output: &str) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 2 {
            continue;
        }
        let app_id = parts[0].trim();
        if app_id.is_empty() {
            continue;
        }
        let name = parts.get(1).map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or(app_id);
        let version = parts.get(2).map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("—");
        apps.push(InstalledApp {
            name: name.to_string(),
            id: app_id.to_string(),
            version: version.to_string(),
            source: "Flatpak".to_string(),
            publisher: None,
            install_location: None,
        });
    }
    apps
}

/// Parse `snap list` (`Name Version Rev Channel Publisher Notes`).
fn parse_snap_inventory(output: &str) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for (index, line) in output.lines().enumerate() {
        if index == 0 {
            continue;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let name = parts[0];
        let version = parts[1];
        apps.push(InstalledApp {
            name: name.to_string(),
            id: name.to_string(),
            version: version.to_string(),
            source: "Snap".to_string(),
            publisher: None,
            install_location: None,
        });
    }
    apps
}

#[cfg(any(target_os = "windows", test))]
fn optional_string(value: Option<&serde_json::Value>) -> Option<String> {
    value
        .and_then(|value| value.as_str())
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string())
}

/// Parse the JSON emitted by the Windows Uninstall registry PowerShell scan.
/// `ConvertTo-Json` may emit either an array or a single object.
#[cfg(any(target_os = "windows", test))]
fn parse_registry_json(output: &str) -> Vec<InstalledApp> {
    let clean = output.trim_start_matches('\u{feff}').trim();
    if clean.is_empty() {
        return Vec::new();
    }
    let value: serde_json::Value = match serde_json::from_str(clean) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    let items: &[serde_json::Value] = match &value {
        serde_json::Value::Array(items) => items.as_slice(),
        serde_json::Value::Object(_) => std::slice::from_ref(&value),
        _ => return Vec::new(),
    };

    let mut apps = Vec::new();
    for item in items {
        let Some(name) = optional_string(item.get("DisplayName")) else {
            continue;
        };
        let version = optional_string(item.get("DisplayVersion")).unwrap_or_else(|| "—".to_string());
        let publisher = optional_string(item.get("Publisher"));
        let install_location = optional_string(item.get("InstallLocation"));
        let id = optional_string(item.get("RegistryKey")).unwrap_or_else(|| name.clone());

        apps.push(InstalledApp {
            name,
            id,
            version,
            source: "Windows Registry".to_string(),
            publisher,
            install_location,
        });
    }
    apps
}

fn finalize(mut result: InventoryResult) -> InventoryResult {
    let mut seen = HashSet::new();
    result.apps.retain(|app| {
        seen.insert((app.source.clone(), app.id.clone()))
    });
    result.apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.source.cmp(&b.source))
            .then_with(|| a.version.cmp(&b.version))
    });
    result.sources_checked.sort();
    result.sources_checked.dedup();
    result
}

#[cfg(target_os = "linux")]
async fn check_linux() -> InventoryResult {
    let mut result = InventoryResult::default();

    if binary_exists("pacman") {
        let mut foreign = HashSet::new();
        if let Ok(output) = run_capture("pacman", &["-Qm"]).await {
            if output.success {
                for line in output.stdout.lines() {
                    if let Some(name) = line.split_whitespace().next() {
                        foreign.insert(name.to_string());
                    }
                }
                result.sources_checked.push("AUR".to_string());
            }
        }
        match run_capture("pacman", &["-Q"]).await {
            Ok(output) if output.success => {
                result.apps.extend(parse_pacman_list(&output.stdout, &foreign));
                result.sources_checked.push("pacman".to_string());
            }
            Ok(_) => result.warnings.push("pacman: inventory scan failed".to_string()),
            Err(err) => result.warnings.push(format!("pacman: {err}")),
        }
    }

    if binary_exists("dpkg-query") {
        match run_capture("dpkg-query", &["-W", "-f=${binary:Package}\t${Version}\n"]).await {
            Ok(output) if output.success => {
                result.apps.extend(parse_dpkg_list(&output.stdout));
                result.sources_checked.push("DPKG".to_string());
            }
            Ok(_) => result.warnings.push("dpkg-query: inventory scan failed".to_string()),
            Err(err) => result.warnings.push(format!("dpkg-query: {err}")),
        }
    }

    if binary_exists("rpm") {
        match run_capture("rpm", &["-qa", "--qf", "%{NAME}\t%{VERSION}-%{RELEASE}\n"]).await {
            Ok(output) if output.success => {
                result.apps.extend(parse_rpm_list(&output.stdout));
                result.sources_checked.push("RPM".to_string());
            }
            Ok(_) => result.warnings.push("rpm: inventory scan failed".to_string()),
            Err(err) => result.warnings.push(format!("rpm: {err}")),
        }
    }

    if binary_exists("flatpak") {
        match run_capture(
            "flatpak",
            &["list", "--app", "--columns=application,name,version"],
        )
        .await
        {
            Ok(output) if output.success => {
                result.apps.extend(parse_flatpak_list(&output.stdout));
                result.sources_checked.push("Flatpak".to_string());
            }
            Ok(_) => result.warnings.push("flatpak: inventory scan failed".to_string()),
            Err(err) => result.warnings.push(format!("flatpak: {err}")),
        }
    }

    if binary_exists("snap") {
        match run_capture("snap", &["list"]).await {
            Ok(output) if output.success => {
                result.apps.extend(parse_snap_inventory(&output.stdout));
                result.sources_checked.push("Snap".to_string());
            }
            Ok(_) => result.warnings.push("snap: inventory scan failed".to_string()),
            Err(err) => result.warnings.push(format!("snap: {err}")),
        }
    }

    finalize(result)
}

#[cfg(target_os = "windows")]
async fn check_windows() -> InventoryResult {
    let mut result = InventoryResult::default();

    let script = r#"
        $OutputEncoding = [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false);
        $paths = @(
          'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
          'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
          'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
        );
        $apps = @(Get-ItemProperty $paths -ErrorAction SilentlyContinue |
          Where-Object {
            $_.DisplayName -and
            $_.SystemComponent -ne 1 -and
            $_.ParentKeyName -ne 'OperatingSystem'
          } |
          Select-Object DisplayName, DisplayVersion, Publisher, InstallLocation, @{N='RegistryKey';E={$_.PSChildName}});
        if ($apps.Count -eq 0) { '[]' }
        else { ConvertTo-Json -InputObject $apps -Depth 3 -Compress }
    "#;

    match run_capture(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ],
    )
    .await
    {
        Ok(output) if output.success => {
            let apps = parse_registry_json(&output.stdout);
            if apps.is_empty() && !output.stdout.trim().is_empty() {
                result
                    .warnings
                    .push("Windows registry: could not parse installed programs".to_string());
            }
            result.apps.extend(apps);
            result.sources_checked.push("Windows Registry".to_string());
        }
        Ok(_) => result
            .warnings
            .push("powershell: registry scan failed".to_string()),
        Err(err) => result.warnings.push(format!("powershell: {err}")),
    }

    finalize(result)
}

pub async fn get_software_inventory() -> InventoryResult {
    #[cfg(target_os = "linux")]
    {
        check_linux().await
    }
    #[cfg(target_os = "windows")]
    {
        check_windows().await
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        InventoryResult::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pacman_inventory_and_marks_aur() {
        let foreign = HashSet::from(["yay-bin".to_string()]);
        let output = "bash 5.2.037-1\nyay-bin 12.0.0-1\n\n";
        let apps = parse_pacman_list(output, &foreign);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].name, "bash");
        assert_eq!(apps[0].version, "5.2.037-1");
        assert_eq!(apps[0].source, "pacman");
        assert_eq!(apps[1].name, "yay-bin");
        assert_eq!(apps[1].source, "AUR");
    }

    #[test]
    fn parses_dpkg_inventory() {
        let output = "curl\t8.5.0-2\nlibfoo:amd64\t1.2.0\n";
        let apps = parse_dpkg_list(output);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].name, "curl");
        assert_eq!(apps[0].version, "8.5.0-2");
        assert_eq!(apps[0].source, "DPKG");
        assert_eq!(apps[1].id, "libfoo:amd64");
    }

    #[test]
    fn parses_rpm_inventory() {
        let output = "firefox\t128.0-1.fc41\n";
        let apps = parse_rpm_list(output);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "firefox");
        assert_eq!(apps[0].version, "128.0-1.fc41");
        assert_eq!(apps[0].source, "RPM");
    }

    #[test]
    fn parses_flatpak_inventory() {
        let output = "org.videolan.VLC\tVLC\t3.0.20\n";
        let apps = parse_flatpak_list(output);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].id, "org.videolan.VLC");
        assert_eq!(apps[0].name, "VLC");
        assert_eq!(apps[0].version, "3.0.20");
        assert_eq!(apps[0].source, "Flatpak");
    }

    #[test]
    fn parses_snap_inventory() {
        let output = "\
Name     Version  Rev    Channel  Publisher  Size  Notes
firefox  121.0    4000   stable   mozilla    250MB -
";
        let apps = parse_snap_inventory(output);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "firefox");
        assert_eq!(apps[0].version, "121.0");
        assert_eq!(apps[0].source, "Snap");
    }

    #[test]
    fn parses_windows_registry_json_array_and_object() {
        let array = r#"[
          {"DisplayName":"Mozilla Firefox","DisplayVersion":"163.0","Publisher":"Mozilla","InstallLocation":"C:\\Program Files\\Mozilla Firefox","RegistryKey":"Mozilla Firefox"},
          {"DisplayName":"7-Zip","DisplayVersion":null,"RegistryKey":"7-Zip"}
        ]"#;
        let apps = parse_registry_json(array);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].name, "Mozilla Firefox");
        assert_eq!(apps[0].version, "163.0");
        assert_eq!(apps[0].publisher.as_deref(), Some("Mozilla"));
        assert_eq!(
            apps[0].install_location.as_deref(),
            Some("C:\\Program Files\\Mozilla Firefox")
        );
        assert_eq!(apps[1].name, "7-Zip");
        assert_eq!(apps[1].version, "—");
        assert_eq!(apps[1].publisher, None);

        let single = r#"{"DisplayName":"VLC media player","DisplayVersion":"3.0.20","RegistryKey":"VLC"}"#;
        let apps = parse_registry_json(single);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "VLC media player");
    }

    #[test]
    fn ignores_unparseable_registry_output() {
        assert!(parse_registry_json("not json").is_empty());
        assert!(parse_registry_json("").is_empty());
    }

    #[tokio::test]
    #[ignore = "hits the real package managers on this machine"]
    async fn test_live_software_inventory() {
        let result = get_software_inventory().await;
        println!(
            "apps={} sources={:?} warnings={:?}",
            result.apps.len(),
            result.sources_checked,
            result.warnings
        );
        assert!(!result.apps.is_empty() || !result.sources_checked.is_empty());
    }
}
