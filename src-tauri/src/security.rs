/// Heuristic risk assessment for a search result / download.
/// Returns one of: "safe", "caution", "danger".
pub fn assess_risk(title: &str, url: &str, source: &str) -> String {
    let lower = format!("{} {}", title, url).to_lowercase();

    let dangerous_exts = [
        ".exe",
        ".msi",
        ".bat",
        ".cmd",
        ".ps1",
        ".scr",
        ".vbs",
        ".jar",
        ".app",
        ".dmg",
        ".pkg",
        ".appimage",
        ".deb",
        ".rpm",
    ];
    let has_dangerous_ext = dangerous_exts.iter().any(|ext| lower.contains(ext));

    let is_unofficial = source == "Torrent" || source == "Web";

    if has_dangerous_ext && is_unofficial {
        return "danger".into();
    }
    if has_dangerous_ext {
        return "caution".into();
    }
    if is_unofficial {
        return "safe".into();
    }
    "safe".into()
}
