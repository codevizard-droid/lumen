use crate::search::driver::DeviceItem;
use std::process::Command;

pub struct DeviceScanner;

impl DeviceScanner {
    /// List system devices using PowerShell Get-CimInstance Win32_PnPEntity on Windows,
    /// or lspci/lsusb on Linux.
    pub fn get_system_devices() -> Result<Vec<DeviceItem>, String> {
        #[cfg(target_os = "windows")]
        {
            let script = r#"
                $OutputEncoding = [System.Text.Encoding]::UTF8;
                [Console]::OutputEncoding = [System.Text.Encoding]::UTF8;
                $all = Get-CimInstance Win32_PnPEntity | Where-Object { $_.HardwareID -ne $null };
                $res = @();
                foreach ($d in $all) {
                    $isProb = ($d.ConfigManagerErrorCode -ne 0 -or $d.Status -ne "OK");
                    $hw = @($d.HardwareID);
                    if ($hw.Count -gt 0) {
                        $drvVer = $null;
                        try {
                            $drv = Get-CimInstance Win32_PnPSignedDriver -Filter "DeviceID = '$($d.DeviceID)'" | Select-Object -First 1 DriverVersion;
                            if ($drv) { $drvVer = $drv.DriverVersion }
                        } catch {}
                        $res += [PSCustomObject]@{
                            name = if ($d.Name) { $d.Name } else { "Unknown Device" };
                            class = if ($d.PNPClass) { $d.PNPClass } else { "Other" };
                            hardware_ids = $hw;
                            manufacturer = if ($d.Manufacturer) { $d.Manufacturer } else { "Unknown" };
                            is_problem = $isProb;
                            status = if ($d.Status) { $d.Status } else { "OK" };
                            driver_version = if ($drvVer) { $drvVer } else { "N/A" };
                        }
                    }
                }
                $res | ConvertTo-Json -Compress -Depth 4
            "#;

            let output = Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
                .output()
                .map_err(|e| format!("Failed to execute powershell: {}", e))?;

            if !output.status.success() {
                return Err(format!(
                    "PowerShell device query failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                ));
            }

            let stdout = String::from_utf8_lossy(&output.stdout);
            let trimmed = stdout.trim();
            if trimmed.is_empty() {
                return Ok(Vec::new());
            }

            // Can be array or single object
            if let Ok(items) = serde_json::from_str::<Vec<DeviceItem>>(trimmed) {
                return Ok(items);
            } else if let Ok(single) = serde_json::from_str::<DeviceItem>(trimmed) {
                return Ok(vec![single]);
            }

            Ok(Vec::new())
        }

        #[cfg(target_os = "linux")]
        {
            let mut devices = Vec::new();

            // Get PCI devices
            if let Ok(output) = Command::new("lspci").args(["-nn", "-k"]).output() {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    for line in stdout.lines() {
                        if let Some(device) = parse_lspci_line(line) {
                            devices.push(device);
                        }
                    }
                }
            }

            // Get USB devices
            if let Ok(output) = Command::new("lsusb").args(["-t"]).output() {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    for line in stdout.lines() {
                        if let Some(device) = parse_lsusb_line(line) {
                            devices.push(device);
                        }
                    }
                }
            }

            Ok(devices)
        }

        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            Ok(Vec::new())
        }
    }
}

#[cfg(target_os = "linux")]
fn parse_lspci_line(line: &str) -> Option<DeviceItem> {
    // Example: 01:00.0 VGA compatible controller [0300]: NVIDIA Corporation Device [10de:1f95] (rev a1)
    // Subsystem: Hewlett-Packard Company Device [103c:87b2]
    // Kernel driver in use: nvidia
    // Kernel modules: nvidia_drm, nvidia
    
    // We need to parse multi-line output, so this is a simplified version
    // Real implementation would track state across lines
    if line.contains("Kernel driver in use:") || line.contains("Kernel modules:") {
        return None; // These are continuation lines
    }
    
    let parts: Vec<&str> = line.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    
    let rest = parts[1..].join(":").trim().to_string();
    
    // Extract vendor:device IDs
    let mut hardware_ids = Vec::new();
    if let Some(start) = rest.find('[') {
        if let Some(end) = rest[start..].find(']') {
            let id_str = &rest[start+1..start+end];
            if id_str.contains(':') {
                hardware_ids.push(format!("PCI\\VEN_{}&DEV_{}", 
                    &id_str.split(':').next().unwrap_or("0000"),
                    &id_str.split(':').nth(1).unwrap_or("0000").split_whitespace().next().unwrap_or("0000")
                ));
            }
        }
    }
    
    // Extract name (before first '[')
    let name = rest.split('[').next().unwrap_or(rest.as_str()).trim().to_string();
    
    if name.is_empty() {
        return None;
    }
    
    // Determine class
    let class = if name.to_lowercase().contains("vga") || name.to_lowercase().contains("display") || name.to_lowercase().contains("gpu") {
        "Display"
    } else if name.to_lowercase().contains("audio") || name.to_lowercase().contains("sound") {
        "Audio"
    } else if name.to_lowercase().contains("network") || name.to_lowercase().contains("ethernet") || name.to_lowercase().contains("wifi") || name.to_lowercase().contains("wireless") {
        "Network"
    } else if name.to_lowercase().contains("usb") {
        "USB"
    } else if name.to_lowercase().contains("sata") || name.to_lowercase().contains("storage") || name.to_lowercase().contains("nvme") {
        "Storage"
    } else {
        "Other"
    };
    
    Some(DeviceItem {
        name,
        class: class.to_string(),
        hardware_ids,
        manufacturer: "Unknown".to_string(),
        is_problem: false,
        status: "OK".to_string(),
        driver_version: "N/A".to_string(),
    })
}

#[cfg(target_os = "linux")]
fn parse_lsusb_line(line: &str) -> Option<DeviceItem> {
    // Example: /:  Bus 02.Port 1: Dev 1, Class=root_hub, Driver=xhci_hcd/4, 5000M
    // |__ Port 2: Dev 2, If 0, Class=Mass Storage, Driver=uas, 5000M
    //    ID 0bda:b00c Realtek Semiconductor Corp. RTL8852CE Bluetooth
    
    // Look for lines with "ID VID:PID"
    if !line.contains("ID ") {
        return None;
    }
    
    let parts: Vec<&str> = line.split("ID ").collect();
    if parts.len() < 2 {
        return None;
    }
    
    let id_part = parts[1];
    let id_parts: Vec<&str> = id_part.split_whitespace().collect();
    if id_parts.is_empty() {
        return None;
    }
    
    let vid_pid = id_parts[0];
    let name = id_parts[1..].join(" ");
    
    let vid_pid_parts: Vec<&str> = vid_pid.split(':').collect();
    if vid_pid_parts.len() != 2 {
        return None;
    }
    
    let vid = vid_pid_parts[0].to_uppercase();
    let pid = vid_pid_parts[1].to_uppercase();
    
    let mut hardware_ids = Vec::new();
    hardware_ids.push(format!("USB\\VID_{}&PID_{}", vid, pid));
    
    // Determine class from name
    let class = if name.to_lowercase().contains("bluetooth") {
        "Bluetooth"
    } else if name.to_lowercase().contains("wireless") || name.to_lowercase().contains("wifi") || name.to_lowercase().contains("802.11") {
        "Network"
    } else if name.to_lowercase().contains("audio") || name.to_lowercase().contains("sound") || name.to_lowercase().contains("headset") {
        "Audio"
    } else if name.to_lowercase().contains("video") || name.to_lowercase().contains("camera") || name.to_lowercase().contains("webcam") {
        "Camera"
    } else if name.to_lowercase().contains("storage") || name.to_lowercase().contains("flash") || name.to_lowercase().contains("drive") {
        "Storage"
    } else if name.to_lowercase().contains("keyboard") || name.to_lowercase().contains("mouse") || name.to_lowercase().contains("hid") {
        "HID"
    } else {
        "USB"
    };
    
    Some(DeviceItem {
        name: if name.is_empty() { "Unknown USB Device".to_string() } else { name },
        class: class.to_string(),
        hardware_ids,
        manufacturer: "Unknown".to_string(),
        is_problem: false,
        status: "OK".to_string(),
        driver_version: "N/A".to_string(),
    })
}