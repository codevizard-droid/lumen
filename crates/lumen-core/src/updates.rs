// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Third-party software update detection.
//!
//! Lumen asks the platform's own package managers which installed packages
//! have newer versions available and can execute the resulting update
//! commands in-app (ADR-016). Update detection is read-only; execution happens
//! only after the user confirms and, when needed, enters the administrator
//! password for that single operation.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SoftwareUpdate {
    pub name: String,
    pub id: String,
    pub current_version: String,
    pub available_version: String,
    pub source: String,
    pub update_command: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub updates: Vec<SoftwareUpdate>,
    pub installed_count: usize,
    pub sources_checked: Vec<String>,
    pub warnings: Vec<String>,
}

struct CmdOutput {
    stdout: String,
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

/// Parse lines shaped like `name 1.2.3-1 -> 1.2.4-1` (pacman / checkupdates /
/// yay and paru use this format).
fn parse_arrow_updates(output: &str, source: &str, command_prefix: &str) -> Vec<SoftwareUpdate> {
    let mut updates = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("::") || line.starts_with("warning:") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 || parts[2] != "->" {
            continue;
        }
        let name = parts[0];
        let current = parts[1];
        let available = parts[3];
        updates.push(SoftwareUpdate {
            name: name.to_string(),
            id: name.to_string(),
            current_version: current.to_string(),
            available_version: available.to_string(),
            source: source.to_string(),
            update_command: Some(format!("{command_prefix} {name}")),
        });
    }
    updates
}

/// Parse `apt list --upgradable`:
/// `pkg/stable-updates 1.2.3 amd64 [upgradable from: 1.2.2]`
fn parse_apt_upgradable(output: &str) -> Vec<SoftwareUpdate> {
    let mut updates = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("Listing") || line.contains("upgradable from:") == false {
            continue;
        }
        let Some(slash) = line.find('/') else {
            continue;
        };
        let name = &line[..slash];
        let rest: Vec<&str> = line[slash + 1..].split_whitespace().collect();
        if rest.len() < 2 || name.is_empty() {
            continue;
        }
        let available = rest[1];
        let current = line
            .split("upgradable from:")
            .nth(1)
            .map(|value| value.trim().trim_end_matches(']').trim().to_string())
            .unwrap_or_else(|| "—".to_string());

        updates.push(SoftwareUpdate {
            name: name.to_string(),
            id: name.to_string(),
            current_version: current,
            available_version: available.to_string(),
            source: "APT".to_string(),
            update_command: Some(format!("sudo apt install --only-upgrade {name}")),
        });
    }
    updates
}

/// Parse `dnf -q check-update` (exit code 100 when updates exist):
/// `name.x86_64   1.2.3-1.fc41   updates`
fn parse_dnf_check_update(output: &str) -> Vec<SoftwareUpdate> {
    let mut updates = Vec::new();
    let mut in_obsoleting = false;
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("Obsoleting Packages") {
            in_obsoleting = true;
            continue;
        }
        if in_obsoleting || line.starts_with("Last metadata") || line.starts_with("Security:") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let full_name = parts[0];
        let package_name = full_name
            .rsplit_once('.')
            .map(|(name, _arch)| name)
            .unwrap_or(full_name);
        if package_name.is_empty() || !parts[0].contains('.') {
            continue;
        }
        let available = parts[1];
        let _repo = parts[2];
        updates.push(SoftwareUpdate {
            name: package_name.to_string(),
            id: package_name.to_string(),
            current_version: "—".to_string(),
            available_version: available.to_string(),
            source: "DNF".to_string(),
            update_command: Some(format!("sudo dnf upgrade {package_name}")),
        });
    }
    updates
}

/// Parse `zypper -q list-updates`:
/// `v | repo | pkg | 1.0 | 1.1 | x86_64`
fn parse_zypper_updates(output: &str) -> Vec<SoftwareUpdate> {
    let mut updates = Vec::new();
    for line in output.lines() {
        let parts: Vec<&str> = line.split('|').map(|part| part.trim()).collect();
        if parts.len() < 5 || parts[0] != "v" {
            continue;
        }
        let name = parts[2];
        if name.is_empty() {
            continue;
        }
        updates.push(SoftwareUpdate {
            name: name.to_string(),
            id: name.to_string(),
            current_version: parts[3].to_string(),
            available_version: parts[4].to_string(),
            source: "Zypper".to_string(),
            update_command: Some(format!("sudo zypper update {name}")),
        });
    }
    updates
}

/// Parse tab-separated `flatpak remote-ls --updates --columns=application,name,version`.
fn parse_flatpak_updates(
    output: &str,
    installed_versions: &HashMap<String, String>,
) -> Vec<SoftwareUpdate> {
    let mut updates = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 3 {
            continue;
        }
        let app_id = parts[0].trim();
        let name = parts[1].trim();
        let available = parts[2].trim();
        if app_id.is_empty() || available.is_empty() {
            continue;
        }
        let current = installed_versions
            .get(app_id)
            .cloned()
            .unwrap_or_else(|| "—".to_string());
        updates.push(SoftwareUpdate {
            name: if name.is_empty() { app_id.to_string() } else { name.to_string() },
            id: app_id.to_string(),
            current_version: current,
            available_version: available.to_string(),
            source: "Flatpak".to_string(),
            update_command: Some(format!("flatpak update {app_id}")),
        });
    }
    updates
}

/// Parse `snap list` into app name → installed version.
fn parse_snap_list(output: &str) -> HashMap<String, String> {
    let mut versions = HashMap::new();
    for (index, line) in output.lines().enumerate() {
        if index == 0 {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            versions.insert(parts[0].to_string(), parts[1].to_string());
        }
    }
    versions
}

/// Parse `snap refresh --list`:
/// `Name  Version  Rev  Channel  Publisher  Size  Notes`
fn parse_snap_updates(
    output: &str,
    installed_versions: &HashMap<String, String>,
) -> Vec<SoftwareUpdate> {
    let mut updates = Vec::new();
    for (index, line) in output.lines().enumerate() {
        let line = line.trim();
        if index == 0 || line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let name = parts[0];
        let available = parts[1];
        if available == "Version" {
            continue;
        }
        let current = installed_versions
            .get(name)
            .cloned()
            .unwrap_or_else(|| "—".to_string());
        updates.push(SoftwareUpdate {
            name: name.to_string(),
            id: name.to_string(),
            current_version: current,
            available_version: available.to_string(),
            source: "Snap".to_string(),
            update_command: Some(format!("sudo snap refresh {name}")),
        });
    }
    updates
}

#[cfg(any(target_os = "windows", test))]
fn strip_ansi(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(next) = chars.next() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
        } else if c != '\r' {
            result.push(c);
        }
    }
    result
}

#[cfg(any(target_os = "windows", test))]
fn token_starts(line: &str) -> Vec<usize> {
    let chars: Vec<char> = line.chars().collect();
    let mut starts = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_whitespace() {
            starts.push(i);
            while i < chars.len() && !chars[i].is_whitespace() {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    starts
}

/// Parse the fixed-width table printed by `winget upgrade --include-unknown`.
/// Column positions are taken from the header line, so spaces inside package
/// names do not break the parsing.
#[cfg(any(target_os = "windows", test))]
fn parse_winget_upgrade_table(output: &str) -> Vec<SoftwareUpdate> {
    let clean = strip_ansi(output);
    let lines: Vec<&str> = clean
        .split('\n')
        .map(|line| line.trim_end())
        .filter(|line| !line.trim().is_empty())
        .collect();

    let dash_index = lines.iter().position(|line| {
        let trimmed = line.trim();
        trimmed.len() >= 10 && trimmed.chars().all(|c| c == '-' || c.is_whitespace())
    });
    let Some(dash_index) = dash_index else {
        return Vec::new();
    };
    if dash_index == 0 {
        return Vec::new();
    }

    let header = lines[dash_index - 1];
    let starts = token_starts(header);
    if starts.len() < 4 {
        return Vec::new();
    }
    // Winget has Name, Id, Version, Available and usually Source. Use the
    // first five header tokens as column starts.
    let columns: Vec<usize> = starts.into_iter().take(5).collect();

    let mut updates = Vec::new();
    let mut seen = HashSet::new();
    for line in lines.iter().skip(dash_index + 1) {
        let chars: Vec<char> = line.chars().collect();
        if chars.iter().all(|c| c.is_whitespace() || *c == '-') {
            continue;
        }
        let mut fields: Vec<String> = Vec::new();
        for (idx, start) in columns.iter().enumerate() {
            let end = columns.get(idx + 1).copied().unwrap_or(chars.len()).min(chars.len());
            if *start >= chars.len() {
                fields.push(String::new());
                continue;
            }
            fields.push(chars[*start..end].iter().collect::<String>().trim().to_string());
        }
        if fields.len() < 4 {
            continue;
        }
        let name = fields[0].trim();
        let id = fields[1].trim();
        let current = fields[2].trim();
        let available = fields[3].trim();
        if name.is_empty() || id.is_empty() || available.is_empty() {
            continue;
        }
        if !seen.insert((id.to_string(), available.to_string())) {
            continue;
        }
        updates.push(SoftwareUpdate {
            name: name.to_string(),
            id: id.to_string(),
            current_version: if current.is_empty() { "—".to_string() } else { current.to_string() },
            available_version: available.to_string(),
            source: "Winget".to_string(),
            update_command: Some(format!("winget upgrade {id}")),
        });
    }
    updates
}

fn sort_and_dedupe(result: &mut UpdateCheckResult) {
    let mut seen = HashSet::new();
    result.updates.retain(|update| {
        seen.insert((
            update.source.clone(),
            update.id.clone(),
            update.available_version.clone(),
        ))
    });
    result
        .updates
        .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    result.sources_checked.sort();
    result.sources_checked.dedup();
}

/// A parsed update command ready to be spawned without a shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub needs_root: bool,
}

/// True when the command must run through `sudo` (and therefore needs the
/// administrator password for this operation).
pub fn command_needs_root(command: &str) -> bool {
    command.trim().split_whitespace().next() == Some("sudo")
}

fn noninteractive_args(program: &str, args: &mut Vec<String>) {
    let base = program.rsplit('/').next().unwrap_or(program);
    match base {
        "pacman" | "yay" | "paru" => {
            if !args.iter().any(|arg| arg == "--noconfirm") {
                args.insert(0, "--noconfirm".to_string());
            }
        }
        "apt" | "apt-get" => {
            if !args.iter().any(|arg| arg == "-y" || arg == "--yes") {
                args.insert(0, "-y".to_string());
            }
        }
        "dnf" => {
            if !args.iter().any(|arg| arg == "-y" || arg == "--assumeyes") {
                args.insert(0, "-y".to_string());
            }
        }
        "zypper" => {
            if !args.iter().any(|arg| arg == "--non-interactive") {
                args.insert(0, "--non-interactive".to_string());
            }
        }
        "flatpak" => {
            if !args.iter().any(|arg| arg == "-y" || arg == "--assumeyes") {
                args.insert(0, "-y".to_string());
            }
        }
        "winget" => {
            for flag in ["--silent", "--accept-package-agreements", "--accept-source-agreements"] {
                if !args.iter().any(|arg| arg == flag) {
                    args.push(flag.to_string());
                }
            }
        }
        _ => {}
    }
}

/// Split a generated update command into argv and add non-interactive flags so
/// package managers never wait for confirmation on stdin.
pub fn update_command_spec(command: &str) -> Option<UpdateCommandSpec> {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let (needs_root, rest) = if tokens.first() == Some(&"sudo") {
        (true, tokens.get(1..).unwrap_or(&[]))
    } else {
        (false, tokens.as_slice())
    };
    let program = rest.first()?.to_string();
    let mut args: Vec<String> = rest[1..].iter().map(|arg| arg.to_string()).collect();
    noninteractive_args(&program, &mut args);
    Some(UpdateCommandSpec {
        program,
        args,
        needs_root,
    })
}

/// Run one update command. When it needs root, the password is written to
/// `sudo -S`'s stdin and never stored or logged. Output lines from stdout and
/// stderr are passed to `on_line` as they arrive.
pub async fn run_update_command<F: FnMut(String) + Send>(
    command: &str,
    sudo_password: Option<&str>,
    on_line: &mut F,
) -> Result<(), String> {
    let spec = update_command_spec(command).ok_or_else(|| "empty update command".to_string())?;
    let mut cmd = if spec.needs_root {
        let Some(password) = sudo_password.filter(|password| !password.is_empty()) else {
            return Err("administrator password is required".to_string());
        };
        if password.contains(['\n', '\r']) {
            return Err("administrator password contains an invalid line break".to_string());
        }
        let mut cmd = tokio::process::Command::new("sudo");
        cmd.arg("-S")
            .arg("-p")
            .arg("")
            .arg(&spec.program)
            .args(&spec.args);
        cmd
    } else {
        let mut cmd = tokio::process::Command::new(&spec.program);
        cmd.args(&spec.args);
        cmd
    };
    cmd.stdin(if spec.needs_root {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);

    let mut child = cmd
        .spawn()
        .map_err(|error| format!("could not start {}: {error}", spec.program))?;
    if spec.needs_root {
        if let Some(mut stdin) = child.stdin.take() {
            let password = sudo_password.unwrap_or_default();
            if let Err(error) = async {
                stdin.write_all(password.as_bytes()).await?;
                stdin.write_all(b"\n").await?;
                stdin.shutdown().await
            }
            .await
            {
                return Err(format!("could not pass password to sudo: {error}"));
            }
        }
    }

    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    if let Some(stdout) = child.stdout.take() {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    while let Some(line) = rx.recv().await {
        let clean = line.trim_end_matches('\r').to_string();
        if !clean.trim().is_empty() {
            on_line(clean);
        }
    }
    let status = child
        .wait()
        .await
        .map_err(|error| format!("could not wait for {}: {error}", spec.program))?;
    if status.success() {
        Ok(())
    } else {
        let code = status
            .code()
            .map(|code| code.to_string())
            .unwrap_or_else(|| "signal".to_string());
        Err(format!("{} exited with {code}", spec.program))
    }
}

#[cfg(target_os = "linux")]
async fn check_linux() -> UpdateCheckResult {
    let mut result = UpdateCheckResult::default();

    // Arch Linux and derivatives (pacman / checkupdates).
    if binary_exists("pacman") {
        if let Ok(output) = run_capture("pacman", &["-Q"]).await {
            result.installed_count += output
                .stdout
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count();
        }

        let mut updates = Vec::new();
        let mut checked = false;

        if binary_exists("checkupdates") {
            match run_capture("checkupdates", &[]).await {
                Ok(output) if !output.stdout.trim().is_empty() => {
                    updates = parse_arrow_updates(&output.stdout, "pacman", "sudo pacman -S");
                    checked = true;
                }
                Ok(_) => {
                    // checkupdates exits cleanly with no output when there is nothing new.
                    checked = true;
                }
                Err(err) => result.warnings.push(format!("checkupdates: {err}")),
            }
        }

        if !checked {
            if let Ok(output) = run_capture("pacman", &["-Qu"]).await {
                updates = parse_arrow_updates(&output.stdout, "pacman", "sudo pacman -S");
                checked = true;
            }
        }

        if checked {
            result.sources_checked.push("pacman".to_string());
            result.updates.extend(updates);
        }

        // AUR helpers.
        for helper in ["yay", "paru"] {
            if binary_exists(helper) {
                if let Ok(output) = run_capture(helper, &["-Qua"]).await {
                    let updates = parse_arrow_updates(
                        &output.stdout,
                        "AUR",
                        &format!("{helper} -S"),
                    );
                    result.updates.extend(updates);
                    result.sources_checked.push("AUR".to_string());
                }
                break;
            }
        }
    }

    // Debian / Ubuntu.
    if binary_exists("dpkg-query") && binary_exists("apt") {
        if let Ok(output) = run_capture(
            "dpkg-query",
            &["-W", "-f=${binary:Package}\n"],
        )
        .await
        {
            result.installed_count += output
                .stdout
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count();
        }
        if let Ok(output) = run_capture("apt", &["list", "--upgradable"]).await {
            result
                .updates
                .extend(parse_apt_upgradable(&output.stdout));
            result.sources_checked.push("APT".to_string());
        }
    }

    // Fedora / RHEL.
    if binary_exists("dnf") {
        if binary_exists("rpm") {
            if let Ok(output) = run_capture("rpm", &["-qa"]).await {
                result.installed_count += output
                    .stdout
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .count();
            }
        }
        if let Ok(output) = run_capture("dnf", &["-q", "check-update"]).await {
            let mut updates = parse_dnf_check_update(&output.stdout);
            if !updates.is_empty() && binary_exists("rpm") {
                let names: Vec<String> = updates.iter().map(|u| u.id.clone()).collect();
                let mut args: Vec<&str> = vec!["-q", "--qf", "%{NAME} %{VERSION}-%{RELEASE}\n"];
                for name in &names {
                    args.push(name.as_str());
                }
                if let Ok(rpm_output) = run_capture("rpm", &args).await {
                    let mut installed = HashMap::new();
                    for line in rpm_output.stdout.lines() {
                        if let Some((name, version)) = line.split_once(' ') {
                            installed.insert(name.to_string(), version.trim().to_string());
                        }
                    }
                    for update in &mut updates {
                        if let Some(version) = installed.get(&update.id) {
                            update.current_version = version.clone();
                        }
                    }
                }
            }
            result.updates.extend(updates);
            result.sources_checked.push("DNF".to_string());
        }
    }

    // openSUSE.
    if binary_exists("zypper") {
        if let Ok(output) = run_capture("zypper", &["-q", "list-updates"]).await {
            let updates = parse_zypper_updates(&output.stdout);
            result.updates.extend(updates);
            result.sources_checked.push("Zypper".to_string());
        }
    }

    // Flatpak (Flathub and other remotes).
    if binary_exists("flatpak") {
        let mut installed_versions = HashMap::new();
        if let Ok(output) = run_capture(
            "flatpak",
            &["list", "--app", "--columns=application,version"],
        )
        .await
        {
            for line in output.stdout.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                result.installed_count += 1;
                let mut parts = line.split('\t');
                if let (Some(id), Some(version)) = (parts.next(), parts.next()) {
                    installed_versions.insert(id.trim().to_string(), version.trim().to_string());
                }
            }
        }
        match run_capture(
            "flatpak",
            &[
                "remote-ls",
                "--updates",
                "--app",
                "--columns=application,name,version",
            ],
        )
        .await
        {
            Ok(output) => {
                result
                    .updates
                    .extend(parse_flatpak_updates(&output.stdout, &installed_versions));
                result.sources_checked.push("Flatpak".to_string());
            }
            Err(err) => result.warnings.push(format!("flatpak: {err}")),
        }
    }

    // Snap.
    if binary_exists("snap") {
        let mut installed_versions = HashMap::new();
        if let Ok(output) = run_capture("snap", &["list"]).await {
            installed_versions = parse_snap_list(&output.stdout);
            result.installed_count += installed_versions.len();
        }
        if let Ok(output) = run_capture("snap", &["refresh", "--list"]).await {
            result
                .updates
                .extend(parse_snap_updates(&output.stdout, &installed_versions));
            result.sources_checked.push("Snap".to_string());
        }
    }

    sort_and_dedupe(&mut result);
    result
}

#[cfg(target_os = "windows")]
async fn check_windows() -> UpdateCheckResult {
    let mut result = UpdateCheckResult::default();

    // Count installed desktop applications from the Uninstall registry keys.
    let script = r#"
        $paths = @(
          'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
          'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
          'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
        );
        $apps = @(Get-ItemProperty $paths -ErrorAction SilentlyContinue |
          Where-Object { $_.DisplayName -and $_.SystemComponent -ne 1 } |
          Select-Object -ExpandProperty DisplayName -Unique);
        $apps.Count
    "#;
    if let Ok(output) = run_capture(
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
        if let Ok(count) = output.stdout.trim().parse::<usize>() {
            result.installed_count = count;
        }
    }

    if binary_exists("winget") {
        match run_capture(
            "winget",
            &[
                "upgrade",
                "--include-unknown",
                "--accept-source-agreements",
                "--disable-interactivity",
            ],
        )
        .await
        {
            Ok(output) => {
                result
                    .updates
                    .extend(parse_winget_upgrade_table(&output.stdout));
                result.sources_checked.push("Winget".to_string());
            }
            Err(err) => result.warnings.push(format!("winget: {err}")),
        }
    }

    sort_and_dedupe(&mut result);
    result
}

pub async fn check_software_updates() -> UpdateCheckResult {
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
        UpdateCheckResult::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pacman_arrow_lines() {
        let output = "\
aether 4.33.0-1 -> 5.0.2-1
cliamp 2.5.0-1 -> 3.0.2-1
warning: some warning
";
        let updates = parse_arrow_updates(output, "pacman", "sudo pacman -S");
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].name, "aether");
        assert_eq!(updates[0].current_version, "4.33.0-1");
        assert_eq!(updates[0].available_version, "5.0.2-1");
        assert_eq!(
            updates[0].update_command.as_deref(),
            Some("sudo pacman -S aether")
        );
    }

    #[test]
    fn parses_apt_upgradable() {
        let output = "\
Listing...
curl/stable-updates 8.5.0-2 amd64 [upgradable from: 8.5.0-1]
libfoo/noble 1.2.0 amd64 [upgradable from: 1.1.0]
";
        let updates = parse_apt_upgradable(output);
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].current_version, "8.5.0-1");
        assert_eq!(updates[0].available_version, "8.5.0-2");
        assert_eq!(updates[1].name, "libfoo");
    }

    #[test]
    fn parses_dnf_check_update() {
        let output = "\
firefox.x86_64          128.0-1.fc41        updates
kernel-core.x86_64      6.11.0-1.fc41      updates

Obsoleting Packages
old.x86_64              1.0-1.fc41         updates
";
        let updates = parse_dnf_check_update(output);
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].name, "firefox");
        assert_eq!(updates[0].available_version, "128.0-1.fc41");
    }

    #[test]
    fn parses_zypper_updates() {
        let output = "\
v | repo-oss | curl | 8.5.0-1.1 | 8.5.0-2.1 | x86_64
";
        let updates = parse_zypper_updates(output);
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].name, "curl");
        assert_eq!(updates[0].available_version, "8.5.0-2.1");
    }

    #[test]
    fn parses_flatpak_updates() {
        let mut installed = HashMap::new();
        installed.insert("org.videolan.VLC".to_string(), "3.0.20".to_string());
        let output = "org.videolan.VLC\tVLC\t3.0.21\n";
        let updates = parse_flatpak_updates(output, &installed);
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].current_version, "3.0.20");
        assert_eq!(updates[0].available_version, "3.0.21");
    }

    #[test]
    fn parses_snap_updates() {
        let mut installed = HashMap::new();
        installed.insert("firefox".to_string(), "120.0".to_string());
        let output = "\
Name     Version  Rev    Channel  Publisher  Size  Notes
firefox  121.0    4000   stable   mozilla   250MB -
";
        let updates = parse_snap_updates(output, &installed);
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].current_version, "120.0");
        assert_eq!(updates[0].available_version, "121.0");
    }

    #[test]
    fn parses_winget_table_with_spaces_in_names() {
        let output = "\
Name                         Id                 Version   Available Source
---------------------------------------------------------------------------
Mozilla Firefox              Mozilla.Firefox    162.0     163.0     winget
7-Zip                        7zip.7zip          24.09     25.01     winget
";
        let updates = parse_winget_upgrade_table(output);
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].name, "Mozilla Firefox");
        assert_eq!(updates[0].id, "Mozilla.Firefox");
        assert_eq!(updates[0].current_version, "162.0");
        assert_eq!(updates[0].available_version, "163.0");
        assert_eq!(updates[1].name, "7-Zip");
    }

    #[tokio::test]
    #[ignore = "hits the real package managers on this machine"]
    async fn test_live_software_updates() {
        let result = check_software_updates().await;
        println!(
            "installed={} sources={:?} updates={} warnings={:?}",
            result.installed_count,
            result.sources_checked,
            result.updates.len(),
            result.warnings
        );
        assert!(result.installed_count > 0 || !result.sources_checked.is_empty());
    }

    #[test]
    fn update_commands_split_into_noninteractive_argv() {
        assert!(command_needs_root("sudo pacman -S vlc"));
        assert!(!command_needs_root("flatpak update org.videolan.VLC"));
        let spec = update_command_spec("sudo pacman -S vlc").unwrap();
        assert!(spec.needs_root);
        assert_eq!(spec.program, "pacman");
        assert_eq!(spec.args, vec!["--noconfirm", "-S", "vlc"]);
        let apt = update_command_spec("sudo apt install --only-upgrade vlc").unwrap();
        assert_eq!(apt.args, vec!["-y", "install", "--only-upgrade", "vlc"]);
        let zypper = update_command_spec("sudo zypper update vlc").unwrap();
        assert_eq!(zypper.args[0], "--non-interactive");
        let flatpak = update_command_spec("flatpak update org.videolan.VLC").unwrap();
        assert!(!flatpak.needs_root);
        assert_eq!(flatpak.args, vec!["-y", "update", "org.videolan.VLC"]);
        let winget = update_command_spec("winget upgrade VideoLAN.VLC").unwrap();
        assert!(winget.args.contains(&"--silent".to_string()));
        assert!(update_command_spec("   ").is_none());
    }

    #[tokio::test]
    #[cfg(unix)]
    async fn runs_command_and_streams_output_lines() {
        let mut lines = Vec::new();
        run_update_command("echo update-line", None, &mut |line| lines.push(line))
            .await
            .unwrap();
        assert_eq!(lines, vec!["update-line".to_string()]);
        let mut ignored = Vec::new();
        assert!(run_update_command("false", None, &mut |line| ignored.push(line))
            .await
            .is_err());
        let mut rejected = Vec::new();
        let err = run_update_command("sudo true", None, &mut |line| rejected.push(line))
            .await
            .unwrap_err();
        assert!(err.contains("password"));
    }
}
