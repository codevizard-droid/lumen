// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Device enumeration and driver-query routing.
//!
//! The driver centre needs two things from the operating system:
//!
//! 1. **The devices** and their hardware IDs, so the user can pick one instead
//!    of typing an ID by hand.
//! 2. **The right source** for a driver, which is platform- and
//!    distribution-specific.
//!
//! On Windows a hardware ID is a PnP instance ID (`PCI\VEN_10DE&DEV_1F95…`) and
//! the only source is the Microsoft Update Catalog. On Linux the same
//! information lives in `/sys` as separate `vendor`/`device` attributes, and
//! drivers are distribution packages, not catalogue downloads.
//!
//! Everything here is read-only. The Linux path reads `/sys`; nothing loads,
//! unloads, opens or writes a device.

use serde::{Deserialize, Serialize};

/// A device the user can search a driver for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceItem {
    pub name: String,
    pub class: String,
    pub hardware_ids: Vec<String>,
    pub manufacturer: String,
    pub is_problem: bool,
    pub status: String,
    /// Installed driver version when the OS reports it (`N/A` otherwise).
    pub driver_version: String,
}

/// The Linux distribution family whose package manager can resolve a driver.
///
/// Families are grouped rather than enumerated per distribution because the
/// package manager and the package names are what matter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DistroFamily {
    /// Arch Linux and derivatives (Omarchy, EndeavourOS, Manjaro…).
    Arch,
    /// Debian, Ubuntu and derivatives.
    Debian,
    /// Fedora and RHEL derivatives.
    Fedora,
    /// Anything else: no package source is assumed.
    Other,
}

impl DistroFamily {
    /// The command that installs a downloaded package file.
    pub fn install_command(self) -> &'static str {
        match self {
            Self::Arch => "sudo pacman -U <file>",
            Self::Debian => "sudo apt install ./<file>",
            Self::Fedora => "sudo dnf install <file>",
            Self::Other => "install the package with your package manager",
        }
    }

    /// The command that updates the kernel and firmware a device relies on.
    pub fn update_command(self) -> &'static str {
        match self {
            Self::Arch => "sudo pacman -Syu",
            Self::Debian => "sudo apt update && sudo apt upgrade",
            Self::Fedora => "sudo dnf upgrade",
            Self::Other => "update your system with its package manager",
        }
    }
}

/// Parse `/etc/os-release` content into a family.
///
/// Pure so it can be tested on any platform, including the Windows CI runner.
pub fn family_from_os_release(text: &str) -> DistroFamily {
    let mut id = String::new();
    let mut like = String::new();
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"').to_lowercase();
        match key.trim() {
            "ID" => id = value,
            "ID_LIKE" => like = value,
            _ => {}
        }
    }

    let haystack = format!("{id} {like}");
    let has = |needle: &str| haystack.split_whitespace().any(|word| word == needle);

    if has("arch") {
        DistroFamily::Arch
    } else if has("debian") || has("ubuntu") {
        DistroFamily::Debian
    } else if has("fedora") || has("rhel") || has("centos") {
        DistroFamily::Fedora
    } else {
        DistroFamily::Other
    }
}

/// The family of the running distribution.
pub fn detect_family() -> DistroFamily {
    std::fs::read_to_string("/etc/os-release")
        .map(|text| family_from_os_release(&text))
        .unwrap_or(DistroFamily::Other)
}

/// The platform the binary was built for, kept as data so routing stays
/// testable on every target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Linux,
    Macos,
    Other,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "macos") {
            Self::Macos
        } else {
            Self::Other
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Linux => "Linux",
            Self::Macos => "macOS",
            Self::Other => "unknown",
        }
    }
}

/// A hardware vendor the Linux backend can resolve to a distribution package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VendorId {
    /// Four-digit hexadecimal PCI vendor id, e.g. `10DE`.
    pub vendor: String,
    /// Human-readable vendor name, e.g. `NVIDIA`.
    pub name: String,
}

/// Where a driver query should be sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum QueryRoute {
    /// The Microsoft Update Catalog (Windows only).
    Catalog(String),
    /// A distribution package source (Linux only).
    Distribution(VendorId),
    /// A query no backend can use.
    Unknown(String),
}

/// Decide where a hardware ID should be sent on a given platform.
pub fn route_for(platform: Platform, input: &str) -> QueryRoute {
    let raw = input.trim();
    if raw.is_empty() {
        return QueryRoute::Unknown(String::new());
    }

    match platform {
        Platform::Linux => match linux_vendor(raw) {
            Some(vendor) => QueryRoute::Distribution(vendor),
            None if looks_like_hardware_id(raw) => {
                // A Windows PnP id on Linux: name the reason instead of
                // silently querying a catalogue that cannot help.
                QueryRoute::Unknown(raw.to_string())
            }
            None => QueryRoute::Unknown(raw.to_string()),
        },
        Platform::Windows => {
            if looks_like_hardware_id(raw) {
                QueryRoute::Catalog(raw.to_string())
            } else {
                QueryRoute::Unknown(raw.to_string())
            }
        }
        Platform::Macos | Platform::Other => QueryRoute::Unknown(raw.to_string()),
    }
}

/// Decide where a hardware ID should be sent on the running platform.
pub fn route_query(input: &str) -> QueryRoute {
    route_for(Platform::current(), input)
}

/// A PnP-shaped hardware ID (`PCI\VEN_10DE&DEV_1F95`, `USB\VID_046D&PID_C52B`).
fn looks_like_hardware_id(raw: &str) -> bool {
    let upper = raw.to_uppercase();
    upper.contains("VEN_")
        || upper.contains("DEV_")
        || upper.contains("VID_")
        || upper.contains("PID_")
        || upper.contains("ACPI")
}

/// Map an ID to a PCI vendor that ships an out-of-tree Linux driver.
///
/// AMD and Intel graphics, network cards and storage controllers are covered
/// by the in-kernel drivers and `linux-firmware`; they have no package to
/// search for, so they are deliberately absent here.
fn linux_vendor(raw: &str) -> Option<VendorId> {
    let upper = raw.to_uppercase();
    let vendor = if upper.contains("VEN_10DE") || upper.contains("10DE") {
        ("10DE", "NVIDIA")
    } else if upper.contains("VEN_1002") || upper.contains("1002") {
        ("1002", "AMD")
    } else {
        return None;
    };
    Some(VendorId {
        vendor: vendor.0.to_string(),
        name: vendor.1.to_string(),
    })
}

/// What the driver centre should tell the user about this platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformInfo {
    pub platform: Platform,
    /// `platform.label()`, so the UI does not have to map the enum itself.
    pub platform_label: String,
    pub family: DistroFamily,
    /// The source that driver results come from.
    pub driver_source: String,
    /// How a downloaded package is installed.
    pub install_command: String,
    /// Whether the driver centre can return packages on this machine.
    pub available: bool,
}

pub fn platform_info() -> PlatformInfo {
    let platform = Platform::current();
    #[cfg(target_os = "linux")]
    let family = detect_family();
    #[cfg(not(target_os = "linux"))]
    let family = DistroFamily::Other;

    let (driver_source, available) = match platform {
        Platform::Windows => ("Microsoft Update Catalog".to_string(), true),
        Platform::Linux => match family {
            DistroFamily::Arch => ("Arch Linux packages".to_string(), true),
            DistroFamily::Debian => ("Debian / Ubuntu packages".to_string(), true),
            DistroFamily::Fedora => ("Fedora / rpmfusion".to_string(), true),
            DistroFamily::Other => ("No package source configured".to_string(), false),
        },
        Platform::Macos | Platform::Other => ("No driver source".to_string(), false),
    };

    PlatformInfo {
        platform,
        platform_label: platform.label().to_string(),
        family,
        driver_source,
        install_command: family.install_command().to_string(),
        available,
    }
}

/// Enumerate the system devices for the running platform.
pub fn enumerate() -> Vec<DeviceItem> {
    #[cfg(target_os = "linux")]
    {
        linux_sysfs::scan()
    }

    #[cfg(target_os = "windows")]
    {
        windows_pnp::scan()
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Vec::new()
    }
}

/// `/sys` reader for Linux.
#[cfg(target_os = "linux")]
mod linux_sysfs {
    use super::*;
    use std::fs;
    use std::path::Path;

    /// Upper bound on reported functions; a desktop has tens, not thousands.
    const MAX_DEVICES: usize = 250;

    fn vendor_name(vendor: &str) -> String {
        match vendor.to_uppercase().as_str() {
            "1022" => "AMD",
            "10DE" => "NVIDIA",
            "8086" => "Intel",
            "1002" => "AMD/ATI",
            "14E4" => "Broadcom",
            "15B3" => "Mellanox",
            "1AF4" => "Red Hat (virtio)",
            "1D0F" => "Amazon",
            other => other,
        }
        .to_string()
    }

    fn class_label(class: &str) -> String {
        match class {
            "030000" => "Display controller",
            "030200" => "3D controller",
            "038000" => "Display controller",
            "040300" => "Multimedia controller",
            "0c0330" | "0c0320" => "USB controller",
            "028000" => "Network controller",
            "020000" => "Ethernet controller",
            "060400" => "PCI bridge",
            "080600" => "IOMMU",
            _ => "PCI device",
        }
        .to_string()
    }

    /// A device class that is expected to have a driver bound. Bridges and
    /// IOMMUs legitimately run without one.
    fn expects_driver(class: &str) -> bool {
        matches!(
            class,
            "030000" | "030200" | "038000" | "040300" | "0c0330" | "0c0320" | "028000" | "020000"
        )
    }

    fn sysfs_hex(path: &Path, name: &str) -> Option<String> {
        let value = fs::read_to_string(path.join(name)).ok()?;
        let digits = value
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X");
        if digits.is_empty() || digits.len() > 4 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        Some(format!("{digits:0>4}").to_uppercase())
    }

    /// PCI class codes are six hex digits (`0x030000`), unlike the four-digit
    /// vendor and device ids, so they need their own reader.
    fn sysfs_class(path: &Path) -> Option<String> {
        let value = fs::read_to_string(path.join("class")).ok()?;
        let digits = value
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X");
        if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        Some(digits.to_lowercase())
    }

    fn driver_name(path: &Path) -> Option<String> {
        fs::read_link(path.join("driver")).ok().and_then(|target| {
            Path::new(&target)
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
        })
    }

    /// Kernel module version, when the module publishes one in sysfs.
    fn driver_version(driver: Option<&str>) -> String {
        driver
            .and_then(|name| fs::read_to_string(format!("/sys/module/{name}/version")).ok())
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "N/A".to_string())
    }

    pub fn scan() -> Vec<DeviceItem> {
        let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") else {
            return Vec::new();
        };

        let mut devices = Vec::new();
        for entry in entries.flatten().take(MAX_DEVICES) {
            let path = entry.path();
            let (Some(vendor), Some(device)) =
                (sysfs_hex(&path, "vendor"), sysfs_hex(&path, "device"))
            else {
                continue;
            };
            let class = sysfs_class(&path).unwrap_or_default();
            let driver = driver_name(&path);
            let version = driver_version(driver.as_deref());
            let vendor_label = vendor_name(&vendor);
            let class_label = class_label(&class);

            devices.push(DeviceItem {
                name: format!("{vendor_label} {device} · {class_label}"),
                class: class_label,
                hardware_ids: vec![format!("PCI\\VEN_{vendor}&DEV_{device}")],
                manufacturer: vendor_label,
                is_problem: driver.is_none() && expects_driver(&class),
                status: driver.unwrap_or_else(|| "no driver bound".into()),
                driver_version: version,
            });
        }

        devices
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn pci_class_is_read_as_six_hex_digits() {
            let dir = std::env::temp_dir().join(format!("lumen-class-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("class"), "0x030000\n").unwrap();

            assert_eq!(sysfs_class(&dir).as_deref(), Some("030000"));
            assert_eq!(class_label("030000"), "Display controller");
            assert!(expects_driver("030000"));
            // Bridges legitimately have no driver.
            assert!(!expects_driver("060400"));

            std::fs::remove_dir_all(&dir).ok();
        }
    }
}

/// PowerShell reader for Windows. Keeps the installed driver version reported
/// by `Win32_PnPSignedDriver` so the UI can show the current version.
#[cfg(target_os = "windows")]
mod windows_pnp {
    use super::*;
    use serde::Deserialize;
    use std::process::Command;

    #[derive(Deserialize)]
    struct RawDevice {
        name: String,
        class: String,
        hardware_ids: Vec<String>,
        manufacturer: String,
        is_problem: bool,
        status: String,
        #[serde(default)]
        driver_version: Option<String>,
    }

    pub fn scan() -> Vec<DeviceItem> {
        let script = r#"
            $OutputEncoding = [System.Text.Encoding]::UTF8;
            [Console]::OutputEncoding = [System.Text.Encoding]::UTF8;
            $all = Get-CimInstance Win32_PnPEntity | Where-Object { $_.HardwareID -ne $null };
            $res = @();
            foreach ($d in $all) {
                $hw = @($d.HardwareID);
                if ($hw.Count -gt 0) {
                    $drvVer = $null;
                    try {
                        $drv = Get-CimInstance Win32_PnPSignedDriver -Filter "DeviceID = '$($d.DeviceID)'" | Select-Object -First 1 DriverVersion;
                        if ($drv) { $drvVer = $drv.DriverVersion }
                    } catch {}
                    $res += [PSCustomObject]@{
                        name = if ($d.Name) { $d.Name } else { 'Unknown Device' };
                        class = if ($d.PNPClass) { $d.PNPClass } else { 'Other' };
                        hardware_ids = $hw;
                        manufacturer = if ($d.Manufacturer) { $d.Manufacturer } else { 'Unknown' };
                        is_problem = ($d.ConfigManagerErrorCode -ne 0 -or $d.Status -ne 'OK');
                        status = if ($d.Status) { $d.Status } else { 'OK' };
                        driver_version = if ($drvVer) { $drvVer } else { 'N/A' };
                    }
                }
            }
            $res | ConvertTo-Json -Compress -Depth 4
        "#;

        let Ok(output) = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .output()
        else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let trimmed = stdout.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }

        let raw: Vec<RawDevice> = match serde_json::from_str(trimmed) {
            Ok(items) => items,
            Err(_) => serde_json::from_str::<RawDevice>(trimmed)
                .map(|one| vec![one])
                .unwrap_or_default(),
        };

        raw.into_iter()
            .map(|device| DeviceItem {
                name: device.name,
                class: device.class,
                hardware_ids: device.hardware_ids,
                manufacturer: device.manufacturer,
                is_problem: device.is_problem,
                status: device.status,
                driver_version: device
                    .driver_version
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| "N/A".to_string()),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arch_and_derivatives_are_recognised() {
        assert_eq!(
            family_from_os_release("NAME=Omarchy\nID=omarchy\nID_LIKE=arch\n"),
            DistroFamily::Arch
        );
        assert_eq!(
            family_from_os_release("ID=endeavouros\nID_LIKE=arch\n"),
            DistroFamily::Arch
        );
    }

    #[test]
    fn debian_and_fedora_families_are_recognised() {
        assert_eq!(
            family_from_os_release("ID=ubuntu\nID_LIKE=debian\n"),
            DistroFamily::Debian
        );
        assert_eq!(
            family_from_os_release("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n"),
            DistroFamily::Debian
        );
        assert_eq!(family_from_os_release("ID=fedora\n"), DistroFamily::Fedora);
        assert_eq!(
            family_from_os_release("ID=almalinux\nID_LIKE=\"rhel centos fedora\"\n"),
            DistroFamily::Fedora
        );
    }

    #[test]
    fn an_unknown_distribution_is_other() {
        assert_eq!(family_from_os_release("ID=gentoo\n"), DistroFamily::Other);
        assert_eq!(family_from_os_release(""), DistroFamily::Other);
    }

    #[test]
    fn linux_routes_nvidia_to_the_distribution() {
        assert_eq!(
            route_for(
                Platform::Linux,
                "PCI\\VEN_10DE&DEV_1F95&SUBSYS_87B2103C&REV_A1"
            ),
            QueryRoute::Distribution(VendorId {
                vendor: "10DE".into(),
                name: "NVIDIA".into(),
            })
        );
    }

    #[test]
    fn linux_does_not_send_intel_to_a_catalogue() {
        assert_eq!(
            route_for(Platform::Linux, "PCI\\VEN_8086&DEV_1901"),
            QueryRoute::Unknown("PCI\\VEN_8086&DEV_1901".into())
        );
    }

    #[test]
    fn windows_routes_a_pnp_id_to_the_catalogue() {
        assert_eq!(
            route_for(Platform::Windows, "PCI\\VEN_10DE&DEV_1F95"),
            QueryRoute::Catalog("PCI\\VEN_10DE&DEV_1F95".into())
        );
    }

    #[test]
    fn free_text_is_never_a_catalogue_query() {
        assert_eq!(
            route_for(Platform::Windows, "nvidia driver please"),
            QueryRoute::Unknown("nvidia driver please".into())
        );
    }

    #[test]
    fn empty_input_is_unknown_on_every_platform() {
        for platform in [Platform::Linux, Platform::Windows, Platform::Macos] {
            assert_eq!(
                route_for(platform, "   "),
                QueryRoute::Unknown(String::new())
            );
        }
    }

    #[test]
    fn install_commands_match_the_family() {
        assert_eq!(
            DistroFamily::Arch.install_command(),
            "sudo pacman -U <file>"
        );
        assert_eq!(
            DistroFamily::Debian.install_command(),
            "sudo apt install ./<file>"
        );
    }

    /// Live smoke test for device enumeration:
    ///   cargo test --lib live_device_enumeration -- --ignored --nocapture
    #[test]
    #[ignore = "reads the running machine's device list"]
    fn live_device_enumeration_lists_devices() {
        let devices = enumerate();
        assert!(!devices.is_empty(), "no devices were enumerated");
        let with_ids: Vec<_> = devices
            .iter()
            .filter(|device| !device.hardware_ids.is_empty())
            .collect();
        assert!(
            !with_ids.is_empty(),
            "devices must carry a hardware id the driver centre can search"
        );
        for device in with_ids.iter().take(5) {
            println!(
                "{} | {} | {}",
                device.name, device.class, device.hardware_ids[0]
            );
        }
    }
}
