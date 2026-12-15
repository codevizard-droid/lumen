use crate::models::{FileGroup, GroupKind, SourceOption, TrustLevel};
use reqwest::Client;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceItem {
    pub name: String,
    pub class: String,
    pub hardware_ids: Vec<String>,
    pub manufacturer: String,
    pub is_problem: bool,
    pub status: String,
    pub driver_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverDetail {
    pub id: String,
    pub title: String,
    pub products: String, // e.g. "Windows 10, Windows 11"
    pub classification: String,
    pub last_updated: String,
    pub version: String,
    pub size_str: String,
    pub size_bytes: Option<u64>,
    pub download_urls: Vec<String>,
    pub hardware_id: String,
    pub score: f64,
}

pub struct DriverEngine;

impl DriverEngine {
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

    /// Search Microsoft Update Catalog for drivers matching the hardware ID
    pub async fn search_catalog(client: &Client, hw_id: &str) -> Result<Vec<DriverDetail>, String> {
        let variants = Self::generate_query_variants(hw_id);

        for query_candidate in variants {
            let search_url = format!(
                "https://www.catalog.update.microsoft.com/Search.aspx?q={}",
                urlencoding::encode(&query_candidate)
            );

            let res = match client.get(&search_url).send().await {
                Ok(r) => r,
                Err(_) => continue,
            };

            if !res.status().is_success() {
                continue;
            }

            let html_text = match res.text().await {
                Ok(t) => t,
                Err(_) => continue,
            };

            if !html_text.contains("flatBlueButtonDownload") {
                continue;
            }

            let to_resolve = {
                let document = Html::parse_document(&html_text);

                let row_sel = match Selector::parse("tr[id$='_R0'], tr[id$='_R1'], tr[id$='_R2'], tr[id$='_R3'], tr[id$='_R4'], tr[id$='_R5'], tr[id$='_R6'], tr[id$='_R7'], tr[id$='_R8'], tr[id$='_R9'], tr[id$='_R10'], tr[id$='_R11'], tr[id$='_R12'], tr[id$='_R13'], tr[id$='_R14'], tr[id$='_R15'], tr[id$='_R16'], tr[id$='_R17'], tr[id$='_R18'], tr[id$='_R19'], tr[id$='_R20'], tr[id$='_R21'], tr[id$='_R22'], tr[id$='_R23'], tr[id$='_R24']") {
                    Ok(s) => s,
                    Err(_) => continue,
                };
                let td_sel = match Selector::parse("td") {
                    Ok(s) => s,
                    Err(_) => continue,
                };
                let a_sel = match Selector::parse("a") {
                    Ok(s) => s,
                    Err(_) => continue,
                };
                let input_sel = match Selector::parse("input.flatBlueButtonDownload") {
                    Ok(s) => s,
                    Err(_) => continue,
                };

                let mut raw_items = Vec::new();

                for row in document.select(&row_sel) {
                    let row_id = row.value().attr("id").unwrap_or_default();
                    let guid = if let Some(idx) = row_id.find('_') {
                        &row_id[..idx]
                    } else {
                        continue;
                    };

                    let tds: Vec<_> = row.select(&td_sel).collect();
                    if tds.len() < 7 {
                        continue;
                    }

                    let title = tds
                        .get(1)
                        .and_then(|td| td.select(&a_sel).next())
                        .map(|a| a.text().collect::<Vec<_>>().join(" ").trim().to_string())
                        .unwrap_or_else(|| "Unknown Driver".to_string());

                    let products = tds
                        .get(2)
                        .map(|td| td.text().collect::<Vec<_>>().join(" ").trim().to_string())
                        .unwrap_or_default();

                    let classification = tds
                        .get(3)
                        .map(|td| td.text().collect::<Vec<_>>().join(" ").trim().to_string())
                        .unwrap_or_default();

                    let last_updated = tds
                        .get(4)
                        .map(|td| td.text().collect::<Vec<_>>().join(" ").trim().to_string())
                        .unwrap_or_default();

                    let version = tds
                        .get(5)
                        .map(|td| td.text().collect::<Vec<_>>().join(" ").trim().to_string())
                        .unwrap_or_default();

                    let size_str = tds
                        .get(6)
                        .map(|td| td.text().collect::<Vec<_>>().join(" ").trim().to_string())
                        .unwrap_or_default();

                    let input_id = row
                        .select(&input_sel)
                        .next()
                        .and_then(|i| i.value().attr("id"))
                        .unwrap_or(guid);

                    raw_items.push((input_id.to_string(), title, products, classification, last_updated, version, size_str));
                }

                raw_items.into_iter().take(10).collect::<Vec<_>>()
            };

            if to_resolve.is_empty() {
                continue;
            }

            let mut results = Vec::new();
            for (id, title, products, classification, last_updated, version, size_str) in to_resolve {
                let urls = Self::resolve_catalog_urls(client, &id).await;
                if !urls.is_empty() {
                    let size_bytes = parse_size_bytes(&size_str);
                    let score = calculate_driver_score(&title, &products, &last_updated);

                    results.push(DriverDetail {
                        id,
                        title,
                        products,
                        classification,
                        last_updated,
                        version,
                        size_str,
                        size_bytes,
                        download_urls: urls,
                        hardware_id: hw_id.to_string(),
                        score,
                    });
                }
            }

            if !results.is_empty() {
                results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
                return Ok(results);
            }
        }

        Ok(Vec::new())
    }

    /// Resolve actual download URLs (.cab, .exe, etc.) from DownloadDialog.aspx
    pub async fn resolve_catalog_urls(client: &Client, update_id: &str) -> Vec<String> {
        let post_data = serde_json::json!({
            "size": 0,
            "updateID": update_id,
            "uidInfo": update_id
        });

        let body = [("updateIDs", format!("[{}]", post_data))];

        let res = client
            .post("https://www.catalog.update.microsoft.com/DownloadDialog.aspx")
            .header("Referer", "https://www.catalog.update.microsoft.com/")
            .form(&body)
            .send()
            .await;

        let mut urls = Vec::new();

        if let Ok(resp) = res {
            if let Ok(text) = resp.text().await {
                // Look for direct URLs in downloadInformation or download.windowsupdate.com
                // e.g. https://catalog.s.download.windowsupdate.com/...
                let parts: Vec<&str> = text.split('"').collect();
                for part in parts {
                    if (part.starts_with("http://") || part.starts_with("https://"))
                        && (part.contains("download.windowsupdate.com") || part.ends_with(".cab") || part.ends_with(".exe") || part.ends_with(".msu"))
                    {
                        if !urls.contains(&part.to_string()) {
                            urls.push(part.to_string());
                        }
                    }
                }
                // Also check single quotes
                let parts_sq: Vec<&str> = text.split('\'').collect();
                for part in parts_sq {
                    if (part.starts_with("http://") || part.starts_with("https://"))
                        && (part.contains("download.windowsupdate.com") || part.ends_with(".cab") || part.ends_with(".exe") || part.ends_with(".msu"))
                    {
                        if !urls.contains(&part.to_string()) {
                            urls.push(part.to_string());
                        }
                    }
                }
            }
        }

        urls
    }

    /// Convert driver search results into Lumen standard FileGroups
    pub fn to_file_groups(drivers: Vec<DriverDetail>) -> Vec<FileGroup> {
        if drivers.is_empty() {
            return Vec::new();
        }

        // We group them into 1-3 best candidate groups or individual options
        // Each driver detail becomes a group or they can be grouped as the top best matches
        let mut groups = Vec::new();

        for (idx, driver) in drivers.into_iter().enumerate() {
            let primary_url = driver.download_urls.first().cloned().unwrap_or_default();
            
            let source_opt = SourceOption {
                id: format!("driver-ms-{}", driver.id),
                title: format!("{} ({})", driver.title, driver.products),
                url: primary_url,
                source: "Microsoft Update Catalog".to_string(),
                trust: TrustLevel::Official,
                rating: 5,
                size: driver.size_bytes,
                seeders: None,
                risk: "safe".to_string(),
                description: Some(format!(
                    "Version: {} | Released: {} | Category: {}",
                    if driver.version.is_empty() { "N/A" } else { &driver.version },
                    if driver.last_updated.is_empty() { "N/A" } else { &driver.last_updated },
                    driver.classification
                )),
                thumbnail: None,
                score: driver.score,
            };

            let group = FileGroup {
                id: format!("group-driver-{}", idx),
                title: driver.title.clone(),
                category: "driver".to_string(),
                score: driver.score,
                exact: idx == 0,
                kind: GroupKind::Product,
                parent: None,
                has_official: true,
                sources: vec![source_opt],
                provider_status: None,
            };

            groups.push(group);
        }

        groups
    }
}

fn parse_size_bytes(s: &str) -> Option<u64> {
    let s = s.trim().to_uppercase();
    if s.is_empty() || s == "N/A" {
        return None;
    }
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.is_empty() {
        return None;
    }
    let num = parts[0].parse::<f64>().ok()?;
    let unit = parts.get(1).copied().unwrap_or("KB");
    match unit {
        "B" | "BYTES" => Some(num as u64),
        "KB" => Some((num * 1024.0) as u64),
        "MB" => Some((num * 1024.0 * 1024.0) as u64),
        "GB" => Some((num * 1024.0 * 1024.0 * 1024.0) as u64),
        _ => Some(num as u64),
    }
}

fn calculate_driver_score(title: &str, products: &str, last_updated: &str) -> f64 {
    let mut score = 80.0;

    let lower_title = title.to_lowercase();
    let lower_prod = products.to_lowercase();

    // Prefer modern Windows 11 & Windows 10 x64
    if lower_prod.contains("windows 11") {
        score += 20.0;
    } else if lower_prod.contains("windows 10") {
        score += 15.0;
    }
    if lower_prod.contains("x64") || lower_prod.contains("64-bit") || lower_title.contains("x64") {
        score += 10.0;
    }

    // Try to parse year from last_updated e.g. "1/2/2023"
    if let Some(year_str) = last_updated.split('/').last() {
        if let Ok(year) = year_str.trim().parse::<u32>() {
            if year >= 2020 {
                score += ((year - 2015) as f64) * 2.0;
            }
        }
    }

    score
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_size_bytes_handles_various_units() {
        assert_eq!(parse_size_bytes("60 KB"), Some(61440));
        assert_eq!(parse_size_bytes("1.5 MB"), Some(1572864));
        assert_eq!(parse_size_bytes(""), None);
        assert_eq!(parse_size_bytes("N/A"), None);
    }

    #[test]
    fn score_prioritizes_modern_os_and_x64() {
        let modern_score = calculate_driver_score("Intel Display", "Windows 11 x64", "5/12/2023");
        let old_score = calculate_driver_score("Intel Display", "Windows 7 32-bit", "5/12/2012");
        assert!(modern_score > old_score);
    }

    #[test]
    fn query_variants_extracts_ven_dev_and_subsys() {
        let full = "PCI\\VEN_10DE&DEV_1F95&SUBSYS_87B2103C&REV_A1";
        let variants = DriverEngine::generate_query_variants(full);
        assert!(variants.contains(&"PCI\\VEN_10DE&DEV_1F95&SUBSYS_87B2103C".to_string()));
        assert!(variants.contains(&"PCI\\VEN_10DE&DEV_1F95".to_string()));
        assert!(variants.contains(&"VEN_10DE DEV_1F95".to_string()));
    }

    #[tokio::test]
    #[ignore = "hits live Microsoft Update Catalog"]
    async fn live_driver_search_with_full_subsys_hwid() {
        let client = Client::new();
        // NVIDIA GTX 1650 Ti full hardware ID from this Windows system
        let results = DriverEngine::search_catalog(&client, "PCI\\VEN_10DE&DEV_1F95&SUBSYS_87B2103C&REV_A1")
            .await
            .expect("Catalog search should succeed");
        assert!(!results.is_empty(), "Should find drivers even with full complex hardware ID");
        assert!(!results[0].download_urls.is_empty());
    }
}
