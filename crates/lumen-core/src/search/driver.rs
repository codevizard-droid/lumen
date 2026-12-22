// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Driver centre.
//!
//! The centre answers one question: *where does this machine get a driver for
//! this device?* The answer is platform-specific and never shared between
//! platforms:
//!
//! - **Windows** — the Microsoft Update Catalog. Only a PnP hardware ID is a
//!   valid input, and only a Windows driver store can install the `.cab` it
//!   returns.
//! - **Linux** — the distribution's own packages. The kernel ships the drivers
//!   for almost everything (AMD/Intel graphics, network, storage); only the
//!   proprietary NVIDIA module is a separate package. The package URL is
//!   resolved with the platform's own tooling (`pacman -Sp`, `apt-get
//!   --print-uris`) or, for Fedora, from rpmfusion's repository metadata.
//!
//! A Linux build therefore never queries the Microsoft catalogue, and a
//! Windows build never offers a `.pkg.tar.zst`. The route is decided in
//! [`crate::device::route_query`]; this module executes it.
//!
//! Everything in [`parse`] is pure and tested on every platform; the shell
//! calls and HTTP fetches are thin wrappers around it.

pub use crate::device::DeviceItem;
use crate::device::{DistroFamily, QueryRoute, detect_family, route_query};
use crate::models::{FileGroup, GroupKind, SourceOption, TrustLevel};
use reqwest::Client;
use serde::{Deserialize, Serialize};

/// One downloadable driver package.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverDetail {
    pub id: String,
    pub title: String,
    /// The operating systems the package targets.
    pub products: String,
    /// What kind of package this is ("kernel module", "graphics driver"…).
    pub classification: String,
    pub last_updated: String,
    pub version: String,
    pub size_str: String,
    pub size_bytes: Option<u64>,
    pub download_urls: Vec<String>,
    pub hardware_id: String,
    pub score: f64,
    /// The source label shown in the UI ("Arch Linux packages"…).
    pub source: String,
    pub trust: TrustLevel,
    /// Advisory risk label (ADR-004); a driver package is executable content.
    pub risk: String,
    /// How the downloaded file is installed.
    pub install_command: String,
}

/// The HTTP client the driver centre uses. Vendor and distribution endpoints
/// are ordinary web servers, so the browser user agent is appropriate; the
/// timeout is short because these are metadata requests, not transfers.
pub fn client() -> Client {
    Client::builder()
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
        )
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .unwrap_or_else(|_| Client::new())
}

/// Generate all sensible query variants from a raw Hardware ID string
/// to ensure maximum chance of finding matching drivers across catalogues.
pub fn generate_query_variants(raw: &str) -> Vec<String> {
    let mut variants = Vec::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return variants;
    }

    // 1. Exact raw query (e.g. PCI\VEN_10DE&DEV_1F95&SUBSYS_87B2103C&REV_A1)
    variants.push(trimmed.to_string());

    // 2. Query without &REV_xxxx
    if let Some(rev_idx) = trimmed.find("&REV_") {
        let no_rev = trimmed[..rev_idx].to_string();
        if !variants.contains(&no_rev) {
            variants.push(no_rev);
        }
    } else if let Some(rev_idx) = trimmed.find("&rev_") {
        let no_rev = trimmed[..rev_idx].to_string();
        if !variants.contains(&no_rev) {
            variants.push(no_rev);
        }
    }

    // 3. Extract core VEN and DEV (e.g. "VEN_10DE&DEV_1F95" or "PCI\VEN_10DE&DEV_1F95")
    let upper = trimmed.to_uppercase();
    if let Some(ven_idx) = upper.find("VEN_") {
        if let Some(dev_idx) = upper.find("&DEV_") {
            if dev_idx > ven_idx {
                let ven_part = &upper[ven_idx..dev_idx]; // e.g. "VEN_10DE"
                let after_dev = &upper[dev_idx + 1..]; // e.g. "DEV_1F95&SUBSYS..."
                let dev_part = if let Some(amp_idx) = after_dev.find('&') {
                    &after_dev[..amp_idx]
                } else {
                    after_dev
                }; // e.g. "DEV_1F95"

                let pci_form = format!("PCI\\{}&{}", ven_part, dev_part);
                let spaced_form = format!("{} {}", ven_part, dev_part);
                let combined_form = format!("{}&{}", ven_part, dev_part);

                if !variants.contains(&pci_form) {
                    variants.push(pci_form);
                }
                if !variants.contains(&spaced_form) {
                    variants.push(spaced_form);
                }
                if !variants.contains(&combined_form) {
                    variants.push(combined_form);
                }
            }
        }
    }

    // 4. Extract core VID and PID (e.g. "USB\VID_0BDA&PID_B00C" or "VID_0BDA PID_B00C")
    if let Some(vid_idx) = upper.find("VID_") {
        if let Some(pid_idx) = upper.find("&PID_") {
            if pid_idx > vid_idx {
                let vid_part = &upper[vid_idx..pid_idx];
                let after_pid = &upper[pid_idx + 1..];
                let pid_part = if let Some(amp_idx) = after_pid.find('&') {
                    &after_pid[..amp_idx]
                } else {
                    after_pid
                };

                let usb_form = format!("USB\\{}&{}", vid_part, pid_part);
                let spaced_form = format!("{} {}", vid_part, pid_part);
                let combined_form = format!("{}&{}", vid_part, pid_part);

                if !variants.contains(&usb_form) {
                    variants.push(usb_form);
                }
                if !variants.contains(&spaced_form) {
                    variants.push(spaced_form);
                }
                if !variants.contains(&combined_form) {
                    variants.push(combined_form);
                }
            }
        }
    }

    // 5. ACPI / PNP IDs e.g. ACPI\VEN_PNP&DEV_0C09 or PNP0C09
    if upper.contains("ACPI") || upper.contains("PNP") {
        if let Some(dev_idx) = upper.find("DEV_") {
            let code = &upper[dev_idx + 4..];
            let clean_code = if let Some(end) = code.find('&') {
                &code[..end]
            } else {
                code
            };
            let pnp_id = format!("PNP{}", clean_code);
            if !variants.contains(&pnp_id) {
                variants.push(pnp_id);
            }
            if !variants.contains(&clean_code.to_string()) {
                variants.push(clean_code.to_string());
            }
        }
    }

    // 6. Generic name or clean ID fallback (replace backslashes with space)
    let space_slashes = trimmed.replace('\\', " ").replace('&', " ");
    if !variants.contains(&space_slashes) {
        variants.push(space_slashes);
    }

    variants
}

/// Search for drivers using the running platform's source.
pub async fn search(client: &Client, hardware_id: &str) -> Result<Vec<DriverDetail>, String> {
    #[cfg(target_os = "linux")]
    {
        return linux::search(client, hardware_id).await;
    }

    #[cfg(target_os = "windows")]
    {
        return windows::search(client, hardware_id).await;
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (client, hardware_id);
        Err(format!(
            "The driver centre has no source for {}.",
            crate::device::Platform::current().label()
        ))
    }
}

/// Turn driver results into the same tiles the file search uses.
pub fn to_file_groups(drivers: Vec<DriverDetail>) -> Vec<FileGroup> {
    drivers
        .into_iter()
        .enumerate()
        .map(|(index, driver)| {
            let sources = driver
                .download_urls
                .iter()
                .enumerate()
                .map(|(position, url)| SourceOption {
                    id: format!("driver-{}-{position}", driver.id),
                    title: if position == 0 {
                        format!("{} ({})", driver.title, driver.products)
                    } else {
                        format!(
                            "{} — {}",
                            driver.title,
                            url.rsplit('/').next().unwrap_or(url)
                        )
                    },
                    url: url.clone(),
                    source: driver.source.clone(),
                    trust: driver.trust,
                    rating: if position == 0 { 5 } else { 4 },
                    size: driver.size_bytes,
                    seeders: None,
                    risk: driver.risk.clone(),
                    description: Some(if position == 0 {
                        format!(
                            "{} · version {} · install with {}",
                            driver.classification,
                            if driver.version.is_empty() {
                                "unknown"
                            } else {
                                &driver.version
                            },
                            driver.install_command
                        )
                    } else {
                        driver.classification.clone()
                    }),
                    thumbnail: None,
                    score: driver.score,
                })
                .collect();

            FileGroup {
                id: format!("group-driver-{index}"),
                title: driver.title,
                category: "driver".to_string(),
                score: driver.score,
                exact: index == 0,
                kind: GroupKind::Product,
                parent: None,
                has_official: true,
                sources,
                provider_status: None,
            }
        })
        .collect()
}

/// Pure parsers for the outputs the backends read.
///
/// They live outside the `cfg`-gated modules so the Windows CI runner tests the
/// Linux parsing too, and vice versa.
pub mod parse {

    /// One `pacman -Sp --print-format '%f|%l|%v'` line.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PacmanEntry {
        pub file: String,
        pub url: String,
        pub version: String,
    }

    /// Parse `pacman` output. `file://` locations are cached packages and are
    /// dropped: Lumen downloads over HTTP and cannot fetch a local path.
    pub fn pacman_entries(stdout: &str) -> Vec<PacmanEntry> {
        stdout
            .lines()
            .filter_map(|line| {
                let mut parts = line.trim().split('|');
                let file = parts.next()?.trim();
                let url = parts.next()?.trim();
                let version = parts.next().unwrap_or_default().trim();
                if file.is_empty() || !(url.starts_with("https://") || url.starts_with("http://")) {
                    return None;
                }
                Some(PacmanEntry {
                    file: file.to_string(),
                    url: url.to_string(),
                    version: version.to_string(),
                })
            })
            .collect()
    }

    /// Pick the kernel-module package out of a virtual package's expansion.
    ///
    /// `nvidia` is a virtual package that expands to `…-utils` and `…-dkms`;
    /// the module is the driver, the utils package is a library bundle.
    pub fn pick_package(entries: &[PacmanEntry]) -> Option<&PacmanEntry> {
        let score = |entry: &PacmanEntry| {
            let file = entry.file.to_lowercase();
            let mut score = 0i32;
            if file.contains("dkms") {
                score += 30;
            }
            if file.contains("nvidia") || file.contains("driver") {
                score += 10;
            }
            if file.contains("-utils") {
                score -= 20;
            }
            if file.contains("lib32") || file.contains("settings") || file.contains("prime") {
                score -= 10;
            }
            score
        };
        entries
            .iter()
            .max_by(|a, b| {
                score(a)
                    .cmp(&score(b))
                    .then_with(|| a.version.cmp(&b.version))
            })
            .filter(|entry| score(entry) > 0)
    }

    /// One `apt-get --print-uris download` line: `'URL' filename size hash`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AptUri {
        pub url: String,
        pub file: String,
    }

    pub fn apt_uris(stdout: &str) -> Vec<AptUri> {
        stdout
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                let rest = line.strip_prefix('\'')?;
                let (url, rest) = rest.split_once('\'')?;
                if !url.starts_with("http://") && !url.starts_with("https://") {
                    return None;
                }
                let file = rest.split_whitespace().next()?.to_string();
                Some(AptUri {
                    url: url.to_string(),
                    file,
                })
            })
            .collect()
    }

    /// One `<package>` entry of an rpm `primary.xml`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RpmPackage {
        pub name: String,
        pub arch: String,
        pub version: String,
        pub release: String,
        pub location: String,
    }

    impl RpmPackage {
        pub fn file_name(&self) -> &str {
            self.location.rsplit('/').next().unwrap_or(&self.location)
        }

        pub fn full_version(&self) -> String {
            if self.release.is_empty() {
                self.version.clone()
            } else {
                format!("{}-{}", self.version, self.release)
            }
        }
    }

    /// The `repodata/…-primary.xml.gz` href inside `repomd.xml`.
    pub fn primary_href(repomd: &str) -> Option<String> {
        use quick_xml::Reader;
        use quick_xml::events::Event;

        let mut reader = Reader::from_str(repomd);
        let mut in_primary = false;
        loop {
            match reader.read_event() {
                Ok(Event::Start(event)) | Ok(Event::Empty(event)) => {
                    let name = event.name();
                    if name.as_ref() == "data" {
                        let kind = event
                            .attributes()
                            .flatten()
                            .find(|attribute| attribute.key.as_ref() == "type")
                            .map(|attribute| attribute.value.to_string())
                            .unwrap_or_default();
                        in_primary = kind == "primary";
                    }
                    if name.as_ref() == "location"
                        && in_primary
                        && let Some(href) = event
                            .attributes()
                            .flatten()
                            .find(|attribute| attribute.key.as_ref() == "href")
                    {
                        return Some(href.value.to_string());
                    }
                }
                Ok(Event::End(event)) if event.name().as_ref() == "data" => in_primary = false,
                Ok(Event::Eof) | Err(_) => return None,
                _ => {}
            }
        }
    }

    /// Every `<package>` entry of an rpm `primary.xml`.
    pub fn rpm_packages(xml: &str) -> Vec<RpmPackage> {
        use quick_xml::Reader;
        use quick_xml::events::Event;

        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(true);

        let mut packages = Vec::new();
        let mut current: Option<RpmPackage> = None;
        let mut text_target: Option<&'static str> = None;

        loop {
            match reader.read_event() {
                Ok(Event::Start(event)) => match event.name().as_ref() {
                    "package" => {
                        current = Some(RpmPackage {
                            name: String::new(),
                            arch: String::new(),
                            version: String::new(),
                            release: String::new(),
                            location: String::new(),
                        });
                    }
                    "name" => text_target = Some("name"),
                    "arch" => text_target = Some("arch"),
                    "version" => {
                        if let Some(package) = current.as_mut() {
                            for attribute in event.attributes().flatten() {
                                let value = attribute.value.to_string();
                                match attribute.key.as_ref() {
                                    "ver" => package.version = value,
                                    "rel" => package.release = value,
                                    _ => {}
                                }
                            }
                        }
                    }
                    "location" => {
                        if let Some(package) = current.as_mut()
                            && let Some(href) = event
                                .attributes()
                                .flatten()
                                .find(|attribute| attribute.key.as_ref() == "href")
                        {
                            package.location = href.value.to_string();
                        }
                    }
                    _ => {}
                },
                Ok(Event::Empty(event)) => match event.name().as_ref() {
                    "version" => {
                        if let Some(package) = current.as_mut() {
                            for attribute in event.attributes().flatten() {
                                let value = attribute.value.to_string();
                                match attribute.key.as_ref() {
                                    "ver" => package.version = value,
                                    "rel" => package.release = value,
                                    _ => {}
                                }
                            }
                        }
                    }
                    "location" => {
                        if let Some(package) = current.as_mut()
                            && let Some(href) = event
                                .attributes()
                                .flatten()
                                .find(|attribute| attribute.key.as_ref() == "href")
                        {
                            package.location = href.value.to_string();
                        }
                    }
                    _ => {}
                },
                Ok(Event::Text(event)) => {
                    if let (Some(package), Some(target)) = (current.as_mut(), text_target) {
                        let value = event.xml10_content();
                        match target {
                            "name" => package.name = value.into_owned(),
                            "arch" => package.arch = value.into_owned(),
                            _ => {}
                        }
                    }
                }
                Ok(Event::End(event)) => match event.name().as_ref() {
                    "name" | "arch" => text_target = None,
                    "package" => {
                        if let Some(package) = current.take()
                            && !package.name.is_empty()
                            && !package.location.is_empty()
                        {
                            packages.push(package);
                        }
                    }
                    _ => {}
                },
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
        }

        packages
    }

    /// The newest package with this name, preferring the requested
    /// architecture when both are present.
    pub fn newest<'a>(
        packages: &'a [RpmPackage],
        name: &str,
        arch: &str,
    ) -> Option<&'a RpmPackage> {
        let mut candidates: Vec<&RpmPackage> = packages
            .iter()
            .filter(|package| package.name == name)
            .collect();
        candidates.sort_by(|a, b| {
            let arch_rank = |package: &RpmPackage| if package.arch == arch { 1 } else { 0 };
            arch_rank(a)
                .cmp(&arch_rank(b))
                .then_with(|| a.version.cmp(&b.version))
                .then_with(|| a.release.cmp(&b.release))
        });
        candidates.pop()
    }

    /// Parse a size string such as `"60 KB"` or `"1.5 MB"`.
    ///
    /// Only the Windows catalogue reports a size as text; Linux resolves a
    /// package and knows its name, not its size.
    #[allow(dead_code)]
    pub fn size_bytes(text: &str) -> Option<u64> {
        let text = text.trim().to_uppercase();
        if text.is_empty() || text == "N/A" {
            return None;
        }
        let split = text
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(text.len());
        let number: f64 = text[..split].trim().parse().ok()?;
        let unit = text[split..].trim().replace("BYTES", "B");
        let factor = match unit.as_str() {
            "B" => 1.0,
            "KB" => 1024.0,
            "MB" => 1024.0 * 1024.0,
            "GB" => 1024.0 * 1024.0 * 1024.0,
            _ => return None,
        };
        Some((number * factor) as u64)
    }
}

/// Linux backend: distribution packages.
#[cfg(target_os = "linux")]
mod linux {
    use super::parse::*;
    use super::*;
    use tokio::process::Command;

    /// The packages that carry the NVIDIA driver, per family.
    fn nvidia_packages(family: DistroFamily) -> &'static [&'static str] {
        match family {
            DistroFamily::Arch => &["nvidia", "nvidia-dkms", "nvidia-open-dkms"],
            DistroFamily::Debian => &["nvidia-driver", "nvidia-kernel-dkms"],
            DistroFamily::Fedora => &["akmod-nvidia"],
            DistroFamily::Other => &[],
        }
    }

    pub async fn search(client: &Client, hardware_id: &str) -> Result<Vec<DriverDetail>, String> {
        let route = route_query(hardware_id);
        let vendor = match route {
            QueryRoute::Distribution(vendor) => vendor,
            QueryRoute::Catalog(_) => {
                return Err(
                    "This is a Windows hardware ID. The Microsoft Update Catalog only \
                     serves Windows packages, and Linux installs drivers from its own \
                     repositories. Pick the device from the list, or enter its PCI vendor \
                     (for example 10DE for NVIDIA)."
                        .into(),
                );
            }
            QueryRoute::Unknown(raw) => {
                return Err(format!("'{raw}' is not a hardware ID Lumen can resolve."));
            }
        };

        let family = detect_family();
        if family == DistroFamily::Other {
            return Err(format!(
                "Lumen does not know the package source of this distribution. \
                 Update the system instead: {}",
                family.update_command()
            ));
        }

        if vendor.vendor != "10DE" {
            return Err(format!(
                "{} graphics run on the in-kernel driver plus `linux-firmware`, so there \
                 is no separate driver package to download. Update the system instead: {}",
                vendor.name,
                family.update_command()
            ));
        }

        match family {
            DistroFamily::Arch => arch::search(hardware_id).await,
            DistroFamily::Debian => debian::search(hardware_id).await,
            DistroFamily::Fedora => fedora::search(client, hardware_id).await,
            DistroFamily::Other => unreachable!("handled above"),
        }
    }

    /// The source label for the family.
    fn source_label(family: DistroFamily) -> String {
        match family {
            DistroFamily::Arch => "Arch Linux packages",
            DistroFamily::Debian => "Debian / Ubuntu packages",
            DistroFamily::Fedora => "Fedora / rpmfusion",
            DistroFamily::Other => "Distribution packages",
        }
        .to_string()
    }

    /// The fields every Linux backend knows about a resolved package.
    ///
    /// A struct instead of a long argument list keeps the two adjacent strings
    /// (title and version) from being swapped at a call site.
    struct Package {
        id: String,
        title: String,
        version: String,
        products: String,
        classification: String,
        url: String,
    }

    impl Package {
        fn into_detail(self, family: DistroFamily, hardware_id: &str) -> DriverDetail {
            DriverDetail {
                id: self.id,
                title: self.title,
                products: self.products,
                classification: self.classification,
                last_updated: String::new(),
                version: self.version,
                size_str: String::new(),
                size_bytes: None,
                download_urls: vec![self.url],
                hardware_id: hardware_id.to_string(),
                score: 90.0,
                source: source_label(family),
                trust: TrustLevel::Official,
                // ADR-004: an attributed source still ships an executable, so
                // the advisory label is `caution`, never `safe`.
                risk: "caution".to_string(),
                install_command: family.install_command().to_string(),
            }
        }
    }

    /// Arch: ask pacman to print the download URL (`-Sp` prints, never installs).
    mod arch {
        use super::*;

        pub async fn search(hardware_id: &str) -> Result<Vec<DriverDetail>, String> {
            let family = DistroFamily::Arch;
            let mut last_error = None;

            for package in nvidia_packages(family) {
                let output = Command::new("pacman")
                    .args(["-Sp", "--print-format", "%f|%l|%v", package])
                    .output()
                    .await
                    .map_err(|e| format!("Could not run pacman: {e}"))?;

                if !output.status.success() {
                    last_error = Some(format!(
                        "`{package}` is not available in the configured repositories."
                    ));
                    continue;
                }

                let stdout = String::from_utf8_lossy(&output.stdout);
                let entries = pacman_entries(&stdout);
                let Some(chosen) = pick_package(&entries) else {
                    last_error = Some(format!(
                        "`{package}` resolved to a cached local file, not a downloadable package. \
                         Clear the package cache or refresh the databases and try again."
                    ));
                    continue;
                };

                return Ok(vec![
                    Package {
                        id: format!("arch-{}", chosen.file),
                        title: if chosen.file.contains("dkms") {
                            "NVIDIA kernel module (dkms)".to_string()
                        } else {
                            "NVIDIA driver".to_string()
                        },
                        version: chosen.version.clone(),
                        products: "Arch Linux (x86_64)".to_string(),
                        classification: "Proprietary NVIDIA driver package".to_string(),
                        url: chosen.url.clone(),
                    }
                    .into_detail(family, hardware_id),
                ]);
            }

            Err(last_error.unwrap_or_else(|| {
                "No NVIDIA package was found in the configured repositories.".to_string()
            }))
        }
    }

    /// Debian/Ubuntu: ask apt for the URI of the package (`--print-uris`).
    mod debian {
        use super::*;

        pub async fn search(hardware_id: &str) -> Result<Vec<DriverDetail>, String> {
            let family = DistroFamily::Debian;
            let mut last_error = None;

            for package in nvidia_packages(family) {
                let output = Command::new("apt-get")
                    .args(["--print-uris", "--yes", "download", package])
                    .output()
                    .await
                    .map_err(|e| format!("Could not run apt-get: {e}"))?;

                if !output.status.success() {
                    last_error = Some(format!(
                        "`{package}` is not available for this release. Run `sudo apt update` \
                         and try again."
                    ));
                    continue;
                }

                let stdout = String::from_utf8_lossy(&output.stdout);
                let Some(entry) = apt_uris(&stdout).into_iter().next() else {
                    last_error = Some(format!("`{package}` did not resolve to a download URL."));
                    continue;
                };

                let version = entry
                    .file
                    .trim_end_matches(".deb")
                    .rsplit('_')
                    .nth(1)
                    .unwrap_or("")
                    .to_string();

                return Ok(vec![
                    Package {
                        id: format!("deb-{}", entry.file),
                        title: "NVIDIA driver".to_string(),
                        version,
                        products: "Debian / Ubuntu".to_string(),
                        classification: "Proprietary NVIDIA driver package".to_string(),
                        url: entry.url,
                    }
                    .into_detail(family, hardware_id),
                ]);
            }

            Err(last_error.unwrap_or_else(|| {
                "No NVIDIA package was found in the configured repositories.".to_string()
            }))
        }
    }

    /// Fedora: read rpmfusion's repository metadata over HTTP.
    ///
    /// This is the one Linux family whose package URL is resolved without a
    /// local package manager, because rpmfusion is a separate repository that
    /// is often not enabled yet. The metadata is gzip-compressed XML.
    mod fedora {
        use super::*;
        use std::io::Read;

        const MIRROR: &str = "https://download1.rpmfusion.org";

        pub async fn search(
            client: &Client,
            hardware_id: &str,
        ) -> Result<Vec<DriverDetail>, String> {
            let family = DistroFamily::Fedora;
            let package_name = nvidia_packages(family)[0];
            let mut last_error = None;

            for release in releases() {
                let repo = format!("{MIRROR}/nonfree/fedora/updates/{release}/x86_64");
                let Some(repomd) = fetch_text(client, &format!("{repo}/repodata/repomd.xml")).await
                else {
                    continue;
                };
                let Some(href) = primary_href(&repomd) else {
                    continue;
                };
                let Some(compressed) = fetch_bytes(client, &format!("{repo}/{href}")).await else {
                    continue;
                };
                let Ok(xml) = gunzip(&compressed) else {
                    last_error = Some("rpmfusion metadata could not be decompressed.".to_string());
                    continue;
                };

                let packages = rpm_packages(&xml);
                let Some(package) = newest(&packages, package_name, "x86_64") else {
                    last_error = Some(format!(
                        "`{package_name}` is not published for Fedora {release}."
                    ));
                    continue;
                };

                return Ok(vec![
                    Package {
                        id: format!("rpmfusion-{}", package.file_name()),
                        title: "NVIDIA kernel module (akmod)".to_string(),
                        version: package.full_version(),
                        products: format!("Fedora {release}"),
                        classification: "Proprietary NVIDIA kernel module".to_string(),
                        url: format!("{repo}/{}", package.location),
                    }
                    .into_detail(family, hardware_id),
                ]);
            }

            Err(last_error.unwrap_or_else(|| {
                format!(
                    "Could not read rpmfusion metadata. Check the network connection, or \
                     install the driver directly with `sudo dnf install {package_name}`."
                )
            }))
        }

        /// Fedora releases to try, newest first. Reading the local release is
        /// preferable, but a package tree is published a little later than the
        /// release itself, so the previous one is a fallback.
        fn releases() -> Vec<String> {
            let detected = std::fs::read_to_string("/etc/os-release")
                .ok()
                .and_then(|text| fedora_version(&text));

            match detected {
                Some(version) => {
                    let mut list = vec![version.clone()];
                    if let Ok(number) = version.parse::<u32>() {
                        list.push((number.saturating_sub(1)).to_string());
                    }
                    list
                }
                None => vec!["44".to_string(), "43".to_string()],
            }
        }

        fn fedora_version(os_release: &str) -> Option<String> {
            let mut id = String::new();
            let mut version = String::new();
            for line in os_release.lines() {
                let Some((key, value)) = line.trim().split_once('=') else {
                    continue;
                };
                let value = value.trim().trim_matches('"');
                match key {
                    "ID" => id = value.to_string(),
                    "VERSION_ID" => version = value.to_string(),
                    _ => {}
                }
            }
            (id == "fedora").then_some(version)
        }

        async fn fetch_text(client: &Client, url: &str) -> Option<String> {
            let response = client.get(url).send().await.ok()?;
            response.error_for_status().ok()?.text().await.ok()
        }

        async fn fetch_bytes(client: &Client, url: &str) -> Option<Vec<u8>> {
            let response = client.get(url).send().await.ok()?;
            response
                .error_for_status()
                .ok()?
                .bytes()
                .await
                .ok()
                .map(|bytes| bytes.to_vec())
        }

        fn gunzip(bytes: &[u8]) -> Result<String, std::io::Error> {
            let mut decoder = flate2::read::GzDecoder::new(bytes);
            let mut xml = String::new();
            decoder.read_to_string(&mut xml)?;
            Ok(xml)
        }
    }
}

/// Windows backend: Microsoft Update Catalog.
#[cfg(target_os = "windows")]
mod windows {
    use super::parse::*;
    use super::*;
    use scraper::{Html, Selector};

    pub async fn search(client: &Client, hardware_id: &str) -> Result<Vec<DriverDetail>, String> {
        match route_query(hardware_id) {
            QueryRoute::Catalog(query) => catalog::search(client, &query, hardware_id).await,
            QueryRoute::Unknown(raw) => {
                Err(format!("'{raw}' is not a hardware ID Lumen can resolve."))
            }
            QueryRoute::Distribution(_) => {
                Err("Distribution packages cannot be installed on Windows.".into())
            }
        }
    }

    pub(super) mod catalog {
        use super::*;

        struct Row {
            update_id: String,
            title: String,
            products: String,
            classification: String,
            last_updated: String,
            version: String,
            size: String,
        }

        pub async fn search(
            client: &Client,
            raw_query: &str,
            hardware_id: &str,
        ) -> Result<Vec<DriverDetail>, String> {
            let mut saw_rows = false;
            for query_candidate in generate_query_variants(raw_query) {
                let url = format!(
                    "https://www.catalog.update.microsoft.com/Search.aspx?q={}",
                    urlencoding::encode(&query_candidate)
                );
                let res = match client.get(&url).send().await {
                    Ok(response) => response,
                    Err(_) => continue,
                };
                if !res.status().is_success() {
                    continue;
                }
                let html = match res.text().await {
                    Ok(text) => text,
                    Err(_) => continue,
                };

                let rows = rows(&html);
                if rows.is_empty() {
                    continue;
                }
                saw_rows = true;

                let mut drivers = Vec::new();
                for row in rows.into_iter().take(10) {
                    let urls = resolve_catalog_urls(client, &row.update_id).await;
                    if urls.is_empty() {
                        continue;
                    }
                    drivers.push(DriverDetail {
                        score: calculate_driver_score(
                            &row.title,
                            &row.products,
                            &row.last_updated,
                        ),
                        id: row.update_id,
                        title: row.title,
                        products: row.products,
                        classification: row.classification,
                        last_updated: row.last_updated,
                        version: row.version,
                        size_str: row.size.clone(),
                        size_bytes: size_bytes(&row.size),
                        download_urls: urls,
                        hardware_id: hardware_id.to_string(),
                        source: "Microsoft Update Catalog".into(),
                        trust: TrustLevel::Official,
                        risk: "caution".into(),
                        install_command: "extract the .cab and update the driver from Device Manager"
                            .into(),
                    });
                }

                if !drivers.is_empty() {
                    drivers.sort_by(|a, b| {
                        b.score
                            .partial_cmp(&a.score)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    return Ok(drivers);
                }
            }

            if saw_rows {
                Err("The catalogue returned no downloadable package.".into())
            } else {
                Err("The Microsoft Update Catalog has no driver for this hardware ID.".into())
            }
        }

        fn rows(html: &str) -> Vec<Row> {
            let document = Html::parse_document(html);
            let Ok(row_selector) = Selector::parse("tr[id]") else {
                return Vec::new();
            };
            let Ok(cell_selector) = Selector::parse("td") else {
                return Vec::new();
            };

            let mut rows = Vec::new();
            for row in document.select(&row_selector) {
                let row_id = row.value().attr("id").unwrap_or_default();
                // Catalogue rows are `<guid>_R<n>`.
                let Some(update_id) = row_id.split('_').next() else {
                    continue;
                };
                if !row_id.contains("_R") || update_id.len() < 10 {
                    continue;
                }

                let cells: Vec<String> = row
                    .select(&cell_selector)
                    .map(|cell| cell.text().collect::<Vec<_>>().join(" ").trim().to_string())
                    .collect();
                if cells.len() < 7 {
                    continue;
                }

                rows.push(Row {
                    update_id: update_id.to_string(),
                    title: cells[1].clone(),
                    products: cells[2].clone(),
                    classification: cells[3].clone(),
                    last_updated: cells[4].clone(),
                    version: cells[5].clone(),
                    size: cells[6].clone(),
                });
            }
            rows
        }

        /// Resolve actual download URLs (`.cab`, `.exe`, `.msu`) from
        /// DownloadDialog.aspx.
        pub async fn resolve_catalog_urls(client: &Client, update_id: &str) -> Vec<String> {
            let post_data = serde_json::json!({
                "size": 0,
                "updateID": update_id,
                "uidInfo": update_id
            });
            let body = [("updateIDs", format!("[{}]", post_data))];

            let Ok(response) = client
                .post("https://www.catalog.update.microsoft.com/DownloadDialog.aspx")
                .header("Referer", "https://www.catalog.update.microsoft.com/")
                .form(&body)
                .send()
                .await
            else {
                return Vec::new();
            };
            let Ok(text) = response.text().await else {
                return Vec::new();
            };
            download_urls(&text)
        }

        fn download_urls(document: &str) -> Vec<String> {
            let mut urls: Vec<String> = document
                .split(|c: char| c == '"' || c == '\'')
                .filter(|part| {
                    part.starts_with("http")
                        && (part.contains("download.windowsupdate.com")
                            || part.ends_with(".cab")
                            || part.ends_with(".msu")
                            || part.ends_with(".exe"))
                })
                .map(|part| part.to_string())
                .collect();
            urls.sort();
            urls.dedup();
            urls
        }

        /// Rank a catalogue row: modern Windows and 64-bit packages first,
        /// then newer releases.
        pub fn calculate_driver_score(title: &str, products: &str, last_updated: &str) -> f64 {
            let mut score = 80.0;
            let lower_title = title.to_lowercase();
            let lower_prod = products.to_lowercase();

            if lower_prod.contains("windows 11") {
                score += 20.0;
            } else if lower_prod.contains("windows 10") {
                score += 15.0;
            }
            if lower_prod.contains("x64")
                || lower_prod.contains("64-bit")
                || lower_title.contains("x64")
            {
                score += 10.0;
            }

            if let Some(year_str) = last_updated.split('/').next_back() {
                if let Ok(year) = year_str.trim().parse::<u32>()
                    && year >= 2020
                {
                    score += ((year - 2015) as f64) * 2.0;
                }
            }
            score
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse::*;
    use super::*;

    #[test]
    fn pacman_output_is_parsed_and_cached_files_are_dropped() {
        let stdout = "nvidia-580xx-utils-580.178.04-1.1-x86_64.pkg.tar.zst|https://example.org/nvidia-580xx-utils-580.178.04-1.1-x86_64.pkg.tar.zst|580.178.04-1.1\n\
                      nvidia-open-dkms-615.78.08-1-x86_64.pkg.tar.zst|file:///var/cache/pacman/pkg/nvidia-open-dkms-615.78.08-1-x86_64.pkg.tar.zst|615.78.08-1\n";
        let entries = pacman_entries(stdout);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].version, "580.178.04-1.1");
        assert!(entries[0].url.starts_with("https://"));
    }

    #[test]
    fn the_kernel_module_wins_over_the_utils_bundle() {
        let entries = pacman_entries(
            "nvidia-580xx-utils-580.178.04-1.1-x86_64.pkg.tar.zst|https://example.org/utils.pkg.tar.zst|580.178.04-1.1\n\
             nvidia-580xx-dkms-580.178.04-1.1-x86_64.pkg.tar.zst|https://example.org/dkms.pkg.tar.zst|580.178.04-1.1\n",
        );
        let chosen = pick_package(&entries).expect("a package");
        assert!(chosen.file.contains("dkms"), "picked {}", chosen.file);
    }

    #[test]
    fn apt_print_uris_output_is_parsed() {
        let stdout = "'http://deb.debian.org/debian/pool/main/n/nvidia-graphics-drivers/nvidia-driver_535.183.01-1_amd64.deb' nvidia-driver_535.183.01-1_amd64.deb 1234567 SHA256:abc\n";
        let uris = apt_uris(stdout);
        assert_eq!(uris.len(), 1);
        assert_eq!(uris[0].file, "nvidia-driver_535.183.01-1_amd64.deb");
    }

    #[test]
    fn repomd_points_at_the_primary_metadata() {
        let repomd = r#"<?xml version="1.0"?>
            <repomd xmlns="http://linux.duke.edu/metadata/repo">
              <data type="filelists"><location href="repodata/abc-filelists.xml.gz"/></data>
              <data type="primary"><location href="repodata/def-primary.xml.gz"/></data>
            </repomd>"#;
        assert_eq!(
            primary_href(repomd).as_deref(),
            Some("repodata/def-primary.xml.gz")
        );
    }

    #[test]
    fn rpm_packages_are_read_from_primary_xml() {
        let xml = r#"<?xml version="1.0"?>
            <metadata xmlns="http://linux.duke.edu/metadata/common">
              <package type="rpm">
                <name>akmod-nvidia</name>
                <arch>x86_64</arch>
                <version epoch="0" ver="620.73.04" rel="1.fc45"/>
                <location href="a/akmod-nvidia-620.73.04-1.fc45.x86_64.rpm"/>
              </package>
              <package type="rpm">
                <name>xorg-x11-drv-nvidia</name>
                <arch>x86_64</arch>
                <version epoch="0" ver="620.73.04" rel="1.fc45"/>
                <location href="x/xorg-x11-drv-nvidia-620.73.04-1.fc45.x86_64.rpm"/>
              </package>
            </metadata>"#;
        let packages = rpm_packages(xml);
        assert_eq!(packages.len(), 2);
        let chosen = newest(&packages, "akmod-nvidia", "x86_64").expect("akmod");
        assert_eq!(chosen.full_version(), "620.73.04-1.fc45");
        assert_eq!(
            chosen.file_name(),
            "akmod-nvidia-620.73.04-1.fc45.x86_64.rpm"
        );
    }

    #[test]
    fn size_strings_are_parsed() {
        assert_eq!(size_bytes("60 KB"), Some(61440));
        assert_eq!(size_bytes("1.5 MB"), Some(1572864));
        assert_eq!(size_bytes("N/A"), None);
        assert_eq!(size_bytes(""), None);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn catalog_score_prioritizes_modern_os_and_x64() {
        use super::windows::catalog::calculate_driver_score;
        let modern_score = calculate_driver_score("Intel Display", "Windows 11 x64", "5/12/2023");
        let old_score = calculate_driver_score("Intel Display", "Windows 7 32-bit", "5/12/2012");
        assert!(modern_score > old_score);
    }

    #[tokio::test]
    #[ignore = "hits live Microsoft Update Catalog"]
    async fn live_driver_search_with_full_subsys_hwid() {
        let client = Client::new();
        let results = search(&client, "PCI\\VEN_10DE&DEV_1F95&SUBSYS_87B2103C&REV_A1")
            .await
            .expect("Catalog search should succeed");
        assert!(!results.is_empty(), "Should find drivers even with full complex hardware ID");
        assert!(!results[0].download_urls.is_empty());
    }

    #[test]
    fn query_variants_extracts_ven_dev_and_subsys() {
        let full = "PCI\\VEN_10DE&DEV_1F95&SUBSYS_87B2103C&REV_A1";
        let variants = generate_query_variants(full);
        assert!(variants.contains(&"PCI\\VEN_10DE&DEV_1F95&SUBSYS_87B2103C".to_string()));
        assert!(variants.contains(&"PCI\\VEN_10DE&DEV_1F95".to_string()));
        assert!(variants.contains(&"VEN_10DE DEV_1F95".to_string()));
    }

    /// Live smoke test for the running platform's driver source:
    ///   cargo test --lib live_driver_search -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "asks the local package manager and/or the network"]
    async fn live_driver_search_returns_a_real_package() {
        let client = reqwest::Client::new();
        let drivers = search(&client, "PCI\\VEN_10DE&DEV_1F95")
            .await
            .expect("a driver package should resolve");
        assert!(!drivers.is_empty(), "no package returned");
        let first = &drivers[0];
        println!(
            "{} {} | {} | {}",
            first.source, first.title, first.version, first.download_urls[0]
        );
        assert!(
            first.download_urls[0].starts_with("http"),
            "the package must be an HTTP download: {}",
            first.download_urls[0]
        );
    }

    #[test]
    fn drivers_become_downloadable_tiles() {
        let drivers = vec![DriverDetail {
            id: "rpm-1".into(),
            title: "NVIDIA kernel module".into(),
            products: "Fedora 45".into(),
            classification: "kernel module".into(),
            last_updated: String::new(),
            version: "620.73.04-1.fc45".into(),
            size_str: String::new(),
            size_bytes: None,
            download_urls: vec!["https://example.org/a.rpm".into()],
            hardware_id: "PCI\\VEN_10DE&DEV_1F95".into(),
            score: 90.0,
            source: "Fedora / rpmfusion".into(),
            trust: TrustLevel::Official,
            risk: "caution".into(),
            install_command: "sudo dnf install <file>".into(),
        }];
        let groups = to_file_groups(drivers);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].sources[0].source, "Fedora / rpmfusion");
        assert_eq!(groups[0].sources[0].url, "https://example.org/a.rpm");
        assert!(groups[0].has_official);
    }
}
