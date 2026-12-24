// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

slint::include_modules!();

mod native;

use lumen_core::db::SearchHistoryEntry;
use lumen_core::device::{DeviceItem, Platform, PlatformInfo};
use lumen_core::events::{DriverLogEvent, DriverStatusEvent, EventSink};
use lumen_core::installer::InstallPlan;
use lumen_core::inventory::{InstalledApp, InventoryResult};
use lumen_core::search::driver::DriverDetail;
use lumen_core::settings::{self, AppSettings};
use lumen_core::updater::{self, LumenUpdateInfo};
use lumen_core::updates::{SoftwareUpdate, UpdateCheckResult};
use lumen_core::models::{
    DownloadTask, FileGroup, GroupKind, ResolvedArtifact, SourceOption, TorrentTask, TrustLevel,
};
use lumen_core::Core;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;

const SEARCH_DEBOUNCE_MS: u64 = 350;
const TOAST_VISIBLE_MS: u64 = 2800;
const CONFIRM_CANCEL_MS: u64 = 4000;

/// Bridges `lumen-core` background events into the UI's shared state and
/// wakes the Slint event loop so the views re-render.
struct UiEvents {
    state: Arc<Mutex<Option<SharedState>>>,
    ui: slint::Weak<AppWindow>,
}

impl UiEvents {
    fn wake(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_data_tick(1 - ui.get_data_tick());
        }
    }

    /// Re-project the install dialog after a status or log event.
    fn push_install_update(&self) {
        let Some(shared) = self.state.lock().unwrap().clone() else { return };
        let ui_weak = self.ui.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let st = shared.lock().unwrap();
            if st.install_phase == 1 {
                apply_install_dialog(&ui, &st);
            }
        });
    }
}

impl EventSink for UiEvents {
    fn download_progress(&self, task: &DownloadTask) {
        let Some(shared) = self.state.lock().unwrap().clone() else { return };
        {
            let mut st = shared.lock().unwrap();
            st.put_download(task.clone());
            if matches!(task.status.as_str(), "completed" | "failed") {
                let already_notified = st.download_notified.contains(&(task.id.clone(), task.status.clone()));
                if !already_notified {
                    st.download_notified.insert((task.id.clone(), task.status.clone()));
                    let lang = st.lang;
                    let message = if task.status == "completed" {
                        match lang {
                            1 => format!("Завершено: {}", task.title),
                            2 => format!("Завершено: {}", task.title),
                            _ => format!("Finished: {}", task.title),
                        }
                    } else {
                        match lang {
                            1 => format!("Помилка: {}", task.title),
                            2 => format!("Ошибка: {}", task.title),
                            _ => format!("Failed: {}", task.title),
                        }
                    };
                    st.pending_toast = Some(message);
                    let (notify_title, notify_body) = if task.status == "completed" {
                        (
                            t(lang, "Download complete", "Завантаження завершено", "Загрузка завершена"),
                            task.title.clone(),
                        )
                    } else {
                        (
                            t(lang, "Download failed", "Помилка завантаження", "Ошибка загрузки"),
                            task.title.clone(),
                        )
                    };
                    native::notify(notify_title, &notify_body);
                    if task.status == "completed" && st.settings.auto_open_downloads {
                        let _ = native::open_download_folder(std::path::Path::new(&st.download_dir));
                    }
                }
            }
        }
        self.wake();
    }

    fn download_removed(&self, id: &str) {
        let Some(shared) = self.state.lock().unwrap().clone() else { return };
        {
            let mut st = shared.lock().unwrap();
            st.downloads.retain(|task| task.id != id);
            st.download_notified.retain(|(task_id, _)| task_id != id);
            if st.selected_download.as_deref() == Some(id) {
                st.selected_download = None;
            }
        }
        self.wake();
    }

    fn torrent_progress(&self, task: &TorrentTask) {
        let Some(shared) = self.state.lock().unwrap().clone() else { return };
        {
            let mut st = shared.lock().unwrap();
            st.put_torrent(task.clone());
            if matches!(task.status.as_str(), "completed" | "failed") {
                let already_notified = st.torrent_notified.contains(&(task.id.clone(), task.status.clone()));
                if !already_notified {
                    st.torrent_notified.insert((task.id.clone(), task.status.clone()));
                    let lang = st.lang;
                    let message = if task.status == "completed" {
                        match lang {
                            1 => format!("Торрент завершено: {}", task.name),
                            2 => format!("Торрент завершён: {}", task.name),
                            _ => format!("Torrent finished: {}", task.name),
                        }
                    } else {
                        match lang {
                            1 => format!("Помилка торрента: {}", task.name),
                            2 => format!("Ошибка торрента: {}", task.name),
                            _ => format!("Torrent failed: {}", task.name),
                        }
                    };
                    st.pending_toast = Some(message);
                    let (notify_title, notify_body) = if task.status == "completed" {
                        (
                            t(lang, "Torrent complete", "Торрент завершено", "Торрент завершён"),
                            task.name.clone(),
                        )
                    } else {
                        (
                            t(lang, "Torrent failed", "Помилка торрента", "Ошибка торрента"),
                            task.name.clone(),
                        )
                    };
                    native::notify(notify_title, &notify_body);
                }
            }
        }
        self.wake();
    }

    fn driver_status(&self, event: &DriverStatusEvent) {
        let Some(shared) = self.state.lock().unwrap().clone() else { return };
        {
            let mut st = shared.lock().unwrap();
            if st.install_phase != 1 || st.install_hardware_id != event.hardware_id {
                return;
            }
            st.install_stage = event.stage.clone();
            if let Some(message) = &event.message {
                st.install_log.push(format!("$ {message}"));
                trim_install_log(&mut st.install_log);
            }
        }
        self.push_install_update();
    }

    fn driver_log(&self, event: &DriverLogEvent) {
        let Some(shared) = self.state.lock().unwrap().clone() else { return };
        {
            let mut st = shared.lock().unwrap();
            if st.install_phase != 1 || st.install_hardware_id != event.hardware_id {
                return;
            }
            st.install_log.push(event.line.clone());
            trim_install_log(&mut st.install_log);
        }
        self.push_install_update();
    }
}

/// Shared host state. Everything the UI displays is projected from here into
/// already-localized Slint models on the event-loop thread.
struct AppState {
    core: Arc<Core>,
    rt: tokio::runtime::Handle,
    lang: i32,
    category: i32,
    groups: Vec<FileGroup>,
    search_task: Option<JoinHandle<()>>,
    search_seq: u64,
    selected_group: Option<FileGroup>,
    pending_danger: Option<ResolvedArtifact>,
    toast_seq: u64,
    download_dir: String,
    downloads: Vec<DownloadTask>,
    torrents: Vec<TorrentTask>,
    download_notified: std::collections::HashSet<(String, String)>,
    torrent_notified: std::collections::HashSet<(String, String)>,
    confirm_cancel: Option<(String, u64)>,
    confirm_seq: u64,
    pending_toast: Option<String>,
    selected_download: Option<String>,
    selected_torrent: Option<String>,
    // Search-result source icons (cached favicons, ADR-016 design refresh).
    icon_dir: PathBuf,
    icon_cache: std::collections::HashMap<String, PathBuf>,
    icons_requested: std::collections::HashSet<String>,
    // Drivers (Stage 5).
    platform: PlatformInfo,
    driver_tab: i32,
    driver_query: String,
    driver_examples: Vec<String>,
    driver_devices: Vec<DeviceItem>,
    driver_devices_loaded: bool,
    driver_devices_loading: bool,
    driver_device_filter: String,
    driver_class_filter: String,
    driver_selected_device: Option<usize>,
    driver_results: Vec<DriverDetail>,
    driver_searched_id: String,
    driver_searching: bool,
    driver_error_raw: Option<String>,
    driver_not_found: bool,
    driver_seq: u64,
    // Driver install dialog.
    install_phase: i32,
    install_plan: Option<InstallPlan>,
    install_hardware_id: String,
    install_stage: String,
    install_log: Vec<String>,
    install_status: String,
    install_message: String,
    // Updates.
    updates: Option<UpdateCheckResult>,
    updates_loading: bool,
    updates_error: String,
    updates_filter: String,
    // In-app package update run (ADR-016). The password is never stored here.
    updates_install_open: bool,
    updates_install_running: bool,
    updates_install_done: usize,
    updates_install_total: usize,
    updates_install_current: String,
    updates_install_log: Vec<String>,
    updates_install_error: String,
    updates_install_finished: bool,
    updates_install_success: bool,
    updates_pending: Vec<(String, String)>,
    // Installed software inventory.
    inventory: Option<InventoryResult>,
    inventory_loading: bool,
    inventory_error: String,
    inventory_filter: String,
    inventory_source: String,
    inventory_visible: usize,
    inventory_sort: i32,
    inventory_selected: Option<String>,
    // Search history.
    history: Vec<SearchHistoryEntry>,
    history_loaded: bool,
    history_loading: bool,
    // Settings & auto-update (Stage 6).
    settings: AppSettings,
    settings_draft_dir: String,
    update_checking: bool,
    update_info: Option<LumenUpdateInfo>,
    update_dialog_open: bool,
    update_dialog_rendered: bool,
    update_installing: bool,
    update_progress: f32,
    update_progress_label: String,
    update_status: String,
    update_error: String,
}

type SharedState = Arc<Mutex<AppState>>;

impl AppState {
    fn put_download(&mut self, task: DownloadTask) {
        if let Some(existing) = self.downloads.iter_mut().find(|t| t.id == task.id) {
            *existing = task;
        } else {
            self.downloads.insert(0, task);
        }
    }

    fn put_torrent(&mut self, task: TorrentTask) {
        if let Some(existing) = self.torrents.iter_mut().find(|t| t.id == task.id) {
            *existing = task;
        } else {
            self.torrents.insert(0, task);
        }
        self.torrents.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    }
}

fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("LUMEN_DATA_DIR") {
        return PathBuf::from(dir);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("com.lumen.search")
}

fn lang_code(lang: i32) -> &'static str {
    match lang {
        1 => "uk",
        2 => "ru",
        _ => "en",
    }
}

#[cfg(test)]
fn lang_from_code(code: &str) -> Option<i32> {
    match code {
        "en" => Some(0),
        "uk" => Some(1),
        "ru" => Some(2),
        _ => None,
    }
}

/// Localized string picked by the UI language index (0 en, 1 uk, 2 ru).
fn t(lang: i32, en: &'static str, uk: &'static str, ru: &'static str) -> &'static str {
    match lang {
        1 => uk,
        2 => ru,
        _ => en,
    }
}

fn trust_label(trust: TrustLevel, lang: i32) -> &'static str {
    match (trust, lang) {
        (TrustLevel::Official, 0) => "Official",
        (TrustLevel::Official, 1) => "Офіційне",
        (TrustLevel::Official, _) => "Официальное",
        (TrustLevel::Verified, 0) => "Verified",
        (TrustLevel::Verified, 1) => "Перевірене",
        (TrustLevel::Verified, _) => "Проверенное",
        (TrustLevel::Community, 0) => "Community",
        (TrustLevel::Community, 1) => "Спільнота",
        (TrustLevel::Community, _) => "Сообщество",
    }
}

fn trust_index(trust: TrustLevel) -> i32 {
    match trust {
        TrustLevel::Official => 0,
        TrustLevel::Verified => 1,
        TrustLevel::Community => 2,
    }
}

fn risk_index(risk: &str) -> i32 {
    match risk {
        "danger" => 2,
        "caution" => 1,
        _ => 0,
    }
}

fn risk_label(risk: &str, lang: i32) -> String {
    match risk {
        "danger" => t(
            lang,
            "Potentially unsafe",
            "Потенційно небезпечно",
            "Потенциально небезопасно",
        ),
        "caution" => t(
            lang,
            "Use caution",
            "Будьте обережні",
            "Будьте осторожны",
        ),
        _ => t(
            lang,
            "No known warnings",
            "Немає відомих попереджень",
            "Нет известных предупреждений",
        ),
    }
    .to_string()
}

fn source_label(source: &str, lang: i32) -> String {
    let label = match source {
        "Official" => match lang {
            1 => "Офіційний сайт",
            2 => "Официальный сайт",
            _ => "Official site",
        },
        "Web" => match lang {
            1 => "Файл з мережі",
            2 => "Файл из сети",
            _ => "Web file",
        },
        "Torrent" => match lang {
            1 => "Торрент",
            2 => "Торрент",
            _ => "Torrent",
        },
        "Package Managers" => match lang {
            1 => "Менеджери пакетів",
            2 => "Менеджеры пакетов",
            _ => "Package managers",
        },
        other => other,
    };
    label.to_string()
}

fn rating_stars(rating: u8) -> String {
    let full = rating.min(5) as usize;
    format!("{}{}", "★".repeat(full), "☆".repeat(5 - full))
}

fn format_bytes(bytes: Option<u64>) -> String {
    let Some(bytes) = bytes.filter(|b| *b > 0) else {
        return String::new();
    };
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

fn sources_word(count: usize, lang: i32) -> String {
    match lang {
        1 => {
            if count == 1 {
                "1 джерело".to_string()
            } else {
                format!("{count} джерел")
            }
        }
        2 => {
            if count == 1 {
                "1 источник".to_string()
            } else {
                format!("{count} источников")
            }
        }
        _ => {
            if count == 1 {
                "1 source".to_string()
            } else {
                format!("{count} sources")
            }
        }
    }
}

fn icon_kind(category: &str) -> i32 {
    match category {
        "app" => 7,
        "game" => 12,
        "document" => 8,
        "video" | "audio" | "image" => 9,
        _ => 4,
    }
}

fn matches_category(category: i32, group_category: &str) -> bool {
    match category {
        1 => group_category == "app",
        2 => group_category == "document",
        3 => matches!(group_category, "video" | "audio" | "image"),
        4 => matches!(group_category, "archive" | "other"),
        5 => group_category == "game",
        _ => true,
    }
}

fn kind_label(kind: GroupKind, lang: i32) -> &'static str {
    match kind {
        GroupKind::Product => "",
        GroupKind::Similar => t(lang, "Similar", "Схоже", "Похоже"),
        GroupKind::Extensions => t(lang, "Extension", "Розширення", "Расширение"),
        GroupKind::Fork => t(lang, "Fork", "Форк", "Форк"),
    }
}

fn groups_hint(group: &FileGroup, lang: i32) -> Option<String> {
    let parent = group.parent.as_deref().unwrap_or("");
    match group.kind {
        GroupKind::Extensions => Some(if parent.is_empty() {
            t(lang, "Extension", "Розширення", "Расширение").to_string()
        } else {
            format!(
                "{} {}",
                t(lang, "Extension for", "Розширення для", "Расширение для"),
                parent
            )
        }),
        GroupKind::Fork => Some(if parent.is_empty() {
            t(lang, "Fork", "Форк", "Форк").to_string()
        } else {
            format!("{} {}", t(lang, "Fork of", "Форк від", "Форк от"), parent)
        }),
        GroupKind::Similar => Some(t(lang, "Similar product", "Схожий продукт", "Похожий продукт").to_string()),
        GroupKind::Product => None,
    }
}

/// Short label that distinguishes sources inside the same group: keep the
/// full description for official sources and file-like descriptions for the
/// rest (matches the React `sourceDetail` heuristic).
fn source_detail(source: &SourceOption) -> String {
    let Some(detail) = source.description.as_deref().map(str::trim).filter(|d| !d.is_empty()) else {
        return String::new();
    };
    if source.source == "Official" {
        return detail.to_string();
    }
    let file_like = detail
        .rsplit_once('.')
        .map(|(_, ext)| {
            (2..=6).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric())
        })
        .unwrap_or(false);
    if file_like {
        detail.to_string()
    } else {
        String::new()
    }
}

/// Colour family for a search result card, derived from its category.
fn category_tone(category: &str) -> i32 {
    match category {
        "app" => 0,
        "game" => 5,
        "document" => 1,
        "video" | "audio" | "image" | "media" => 2,
        "archive" => 3,
        _ => 4,
    }
}

/// True when `text` contains `ext` (like ".exe") not followed by another
/// alphanumeric character or a dot, so ".pkg" does not match ".pkg.tar.zst".
fn contains_extension(text: &str, ext: &str) -> bool {
    text.match_indices(ext).any(|(index, _)| {
        text[index + ext.len()..]
            .chars()
            .next()
            .map(|c| !c.is_ascii_alphanumeric() && c != '.')
            .unwrap_or(true)
    })
}

fn contains_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| token.eq_ignore_ascii_case(word))
}

/// Platform hints inferred from the downloadable files in a group.
fn platforms_label(group: &FileGroup) -> String {
    let mut windows = false;
    let mut linux = false;
    let mut macos = false;
    let mut android = false;
    let mut ios = false;
    let mut jar = false;
    for source in &group.sources {
        let text = format!(
            "{} {} {}",
            source.url,
            source.title,
            source.description.as_deref().unwrap_or("")
        )
        .to_lowercase();
        windows |= contains_extension(&text, ".exe")
            || contains_extension(&text, ".msi")
            || contains_extension(&text, ".msix")
            || contains_extension(&text, ".appx")
            || contains_word(&text, "windows")
            || contains_word(&text, "win64")
            || contains_word(&text, "win32");
        linux |= contains_extension(&text, ".deb")
            || contains_extension(&text, ".rpm")
            || contains_extension(&text, ".appimage")
            || contains_extension(&text, ".flatpakref")
            || contains_extension(&text, ".snap")
            || contains_word(&text, "linux");
        macos |= contains_extension(&text, ".dmg")
            || contains_extension(&text, ".pkg")
            || contains_word(&text, "macos")
            || contains_word(&text, "darwin")
            || contains_word(&text, "osx");
        android |= contains_extension(&text, ".apk")
            || contains_extension(&text, ".aab")
            || contains_word(&text, "android");
        ios |= contains_extension(&text, ".ipa");
        jar |= contains_extension(&text, ".jar");
    }
    let mut labels: Vec<&str> = Vec::new();
    if windows {
        labels.push("Windows");
    }
    if linux {
        labels.push("Linux");
    }
    if macos {
        labels.push("macOS");
    }
    if android {
        labels.push("Android");
    }
    if ios {
        labels.push("iOS");
    }
    if jar && labels.is_empty() {
        labels.push("JAR");
    }
    labels.join(" · ")
}

/// Host of the highest-ranked source that has an HTTP(S) URL. Used to fetch
/// the source's favicon for the result card.
fn group_icon_host(group: &FileGroup) -> Option<String> {
    group
        .sources
        .iter()
        .find_map(|source| lumen_core::icons::host_from_url(&source.url))
}

fn tile_from_group(
    index: usize,
    group: &FileGroup,
    lang: i32,
    icon_cache: &std::collections::HashMap<String, PathBuf>,
) -> Option<TileData> {
    let best = group.sources.first()?;
    let mut sources_text = sources_word(group.sources.len(), lang);
    if let Some(parent) = group.parent.as_deref().filter(|p| !p.is_empty()) {
        if matches!(group.kind, GroupKind::Extensions | GroupKind::Fork) {
            sources_text.push_str(" · ");
            sources_text.push_str(parent);
        }
    }
    let warning_label = if group.has_official {
        String::new()
    } else {
        t(lang, "No official", "Без офіційного", "Без официального").to_string()
    };
    let host = group_icon_host(group);
    let icon_path = host.as_ref().and_then(|host| icon_cache.get(host));
    let image = icon_path
        .and_then(|path| slint::Image::load_from_path(path).ok())
        .unwrap_or_default();
    let has_image = image.size().width > 0 && image.size().height > 0;
    let source_text = source_label(&best.source, lang);
    let summary = match &host {
        Some(host) if !host.is_empty() && *host != source_text => format!("{source_text} · {host}"),
        _ => source_text.clone(),
    };
    let description = best
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| {
            if d.chars().count() > 120 {
                format!("{}…", d.chars().take(117).collect::<String>())
            } else {
                d.to_string()
            }
        })
        .unwrap_or_default();
    Some(TileData {
        index: index as i32,
        title: group.title.clone().into(),
        icon_kind: icon_kind(&group.category),
        category_label: category_label(&group.category, lang).into(),
        category_tone: category_tone(&group.category),
        platforms_label: platforms_label(group).into(),
        image,
        has_image,
        summary: summary.into(),
        description: description.into(),
        trust_level: trust_index(best.trust),
        trust_label: trust_label(best.trust, lang).into(),
        rating: rating_stars(best.rating).into(),
        sources_label: sources_text.into(),
        size_label: format_bytes(best.size).into(),
        kind_label: kind_label(group.kind, lang).into(),
        warning_label: warning_label.into(),
        warning_color: slint::Color::from_rgb_u8(232, 192, 125),
    })
}

fn source_kind(source: &SourceOption) -> i32 {
    if source.url.starts_with("magnet:") || source.source == "Torrent" {
        return 2;
    }
    match source.source.as_str() {
        "Package Managers"
        | "Winget"
        | "Snapcraft"
        | "Flathub"
        | "PyPI"
        | "npm"
        | "crates.io"
        | "Fedora / rpmfusion"
        | "Chocolatey"
        | "Scoop"
        | "Microsoft Store"
        | "Microsoft Update Catalog" => return 3,
        _ => {}
    }
    if source.trust == TrustLevel::Official || source.source == "Official" {
        return 0;
    }
    1
}

fn source_explanation(source: &SourceOption, lang: i32) -> String {
    match source_kind(source) {
        0 => t(
            lang,
            "Official source: published by the project's maintainers or its official repository.",
            "Офіційне джерело: опубліковано супровідниками проєкту або в його офіційному репозиторії.",
            "Официальный источник: опубликовано сопровождающими проекта или в его официальном репозитории.",
        )
        .to_string(),
        2 => t(
            lang,
            "Peer-to-peer torrent: download speed depends on seeders.",
            "P2P-торрент: швидкість завантаження залежить від кількості сідів.",
            "P2P-торрент: скорость загрузки зависит от количества сидов.",
        )
        .to_string(),
        3 => t(
            lang,
            "Package manager source: installed through the system package tool.",
            "Джерело менеджера пакетів: встановлюється системним засобом пакетів.",
            "Источник менеджера пакетов: устанавливается системным средством пакетов.",
        )
        .to_string(),
        _ => t(
            lang,
            "Third-party website: the file is hosted outside the official site.",
            "Сторонній веб-сайт: файл розміщено поза офіційним сайтом.",
            "Сторонний веб-сайт: файл размещён вне официального сайта.",
        )
        .to_string(),
    }
}

fn source_data(source: &SourceOption, lang: i32) -> SourceData {
    let is_magnet = source.url.starts_with("magnet:");
    let action_label = if is_magnet {
        t(lang, "Add torrent", "Додати торрент", "Добавить торрент")
    } else {
        t(lang, "Download", "Завантажити", "Скачать")
    };
    let show_risk = source.risk != "safe";
    let host = if is_magnet {
        t(lang, "BitTorrent network", "Мережа BitTorrent", "Сеть BitTorrent").to_string()
    } else {
        lumen_core::icons::host_from_url(&source.url).unwrap_or_default()
    };
    SourceData {
        source_label: source_label(&source.source, lang).into(),
        source_kind: source_kind(source),
        host: host.into(),
        explanation: source_explanation(source, lang).into(),
        is_magnet,
        detail: source_detail(source).into(),
        trust_level: trust_index(source.trust),
        trust_label: trust_label(source.trust, lang).into(),
        rating: if source.rating > 0 {
            rating_stars(source.rating).into()
        } else {
            "".into()
        },
        risk_label: if show_risk {
            risk_label(&source.risk, lang).into()
        } else {
            "".into()
        },
        risk_level: risk_index(&source.risk),
        show_risk,
        size_label: format_bytes(source.size).into(),
        seeders_label: source
            .seeders
            .map(|s| {
                format!(
                    "{} {}",
                    s,
                    t(lang, "seeders", "сідів", "сидов")
                )
            })
            .unwrap_or_default()
            .into(),
        action_label: action_label.into(),
    }
}

fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec <= 0.0 {
        return String::new();
    }
    let formatted = format_bytes(Some(bytes_per_sec.round() as u64));
    if formatted.is_empty() {
        String::new()
    } else {
        format!("{formatted}/s")
    }
}

fn format_eta(remaining_bytes: u64, speed: f64, lang: i32) -> String {
    if remaining_bytes == 0 || speed <= 0.0 {
        return String::new();
    }
    let seconds = (remaining_bytes as f64 / speed).ceil() as u64;
    if seconds == 0 {
        return String::new();
    }
    let duration = if seconds < 60 {
        match lang {
            1 => format!("{seconds} с"),
            2 => format!("{seconds} с"),
            _ => format!("{seconds}s"),
        }
    } else if seconds < 3600 {
        let minutes = seconds / 60;
        let rest = seconds % 60;
        match lang {
            1 => format!("{minutes} хв {rest:02} с"),
            2 => format!("{minutes} мин {rest:02} с"),
            _ => format!("{minutes}m {rest:02}s"),
        }
    } else {
        let hours = seconds / 3600;
        let minutes = (seconds % 3600) / 60;
        match lang {
            1 => format!("{hours} год {minutes:02} хв"),
            2 => format!("{hours} ч {minutes:02} мин"),
            _ => format!("{hours}h {minutes:02}m"),
        }
    };
    match lang {
        1 => format!("ще {duration}"),
        2 => format!("ещё {duration}"),
        _ => format!("ETA {duration}"),
    }
}

fn download_item(task: &DownloadTask, lang: i32, confirming: bool) -> DownloadItem {
    let (status_label, status_level, state) = match task.status.as_str() {
        "queued" => (
            t(lang, "Queued", "У черзі", "В очереди").to_string(),
            0,
            0,
        ),
        "downloading" => (
            t(lang, "Downloading", "Завантаження", "Загрузка").to_string(),
            1,
            1,
        ),
        "paused" => (t(lang, "Paused", "Пауза", "Пауза").to_string(), 3, 2),
        "completed" => (
            t(lang, "Completed", "Завершено", "Завершено").to_string(),
            2,
            3,
        ),
        "failed" => (t(lang, "Failed", "Помилка", "Ошибка").to_string(), 4, 4),
        "cancelled" => (
            t(lang, "Cancelled", "Скасовано", "Отменено").to_string(),
            5,
            5,
        ),
        _ => (task.status.clone(), 0, 0),
    };

    let detail_label = match task.status.as_str() {
        "downloading" => {
            let speed = format_speed(task.speed);
            let percent = format!("{}%", task.progress.round() as i64);
            if speed.is_empty() {
                format!("{} · {}", t(lang, "Starting...", "Запуск...", "Запуск..."), percent)
            } else {
                let eta = format_eta(
                    task.total_bytes.saturating_sub(task.downloaded_bytes),
                    task.speed,
                    lang,
                );
                if eta.is_empty() {
                    format!("{speed} · {percent}")
                } else {
                    format!("{speed} · {percent} · {eta}")
                }
            }
        }
        "failed" => task.error.clone().unwrap_or_default(),
        "paused" | "queued" if task.total_bytes > 0 => format!("{}%", task.progress.round() as i64),
        _ => String::new(),
    };

    let size_label = if task.total_bytes > 0 {
        format!(
            "{} / {}",
            format_bytes(Some(task.downloaded_bytes)),
            format_bytes(Some(task.total_bytes))
        )
    } else if task.downloaded_bytes > 0 {
        format_bytes(Some(task.downloaded_bytes))
    } else {
        String::new()
    };

    DownloadItem {
        id: task.id.clone().into(),
        title: task.title.clone().into(),
        status_label: status_label.into(),
        status_level,
        detail_label: detail_label.into(),
        size_label: size_label.into(),
        progress: task.progress.clamp(0.0, 100.0) as f32,
        state,
        confirming,
    }
}

fn torrent_item(task: &TorrentTask, lang: i32) -> TorrentItem {
    let (status_label, status_level, state) = match task.status.as_str() {
        "queued" => (
            t(lang, "Queued", "У черзі", "В очереди").to_string(),
            0,
            0,
        ),
        "downloading" => (
            t(lang, "Downloading", "Завантаження", "Загрузка").to_string(),
            1,
            1,
        ),
        "paused" => (t(lang, "Paused", "Пауза", "Пауза").to_string(), 2, 2),
        "seeding" | "completed" => (
            t(lang, "Seeding", "Роздача", "Раздача").to_string(),
            3,
            3,
        ),
        "failed" => (t(lang, "Failed", "Помилка", "Ошибка").to_string(), 4, 4),
        _ => (task.status.clone(), 0, 0),
    };

    let detail_label = if task.status == "failed" {
        task.error.clone().unwrap_or_default()
    } else if task.status == "downloading" || task.status == "seeding" {
        let percent = format!("{}%", task.progress.round() as i64);
        let mut parts = vec![percent];
        let down = format_speed(task.download_speed as f64);
        if !down.is_empty() {
            parts.push(format!("↓ {down}"));
        }
        let up = format_speed(task.upload_speed as f64);
        if !up.is_empty() {
            parts.push(format!("↑ {up}"));
        }
        if task.status == "downloading" && task.download_speed > 0 && task.total_size > task.downloaded_bytes {
            let eta = format_eta(
                task.total_size.saturating_sub(task.downloaded_bytes),
                task.download_speed as f64,
                lang,
            );
            if !eta.is_empty() {
                parts.push(eta);
            }
        }
        parts.join(" · ")
    } else {
        format!("{}%", task.progress.round() as i64)
    };

    TorrentItem {
        id: task.id.clone().into(),
        name: task.name.clone().into(),
        status_label: status_label.into(),
        status_level,
        detail_label: detail_label.into(),
        size_label: format_bytes(Some(task.total_size)).into(),
        progress: task.progress.clamp(0.0, 100.0) as f32,
        state,
        peers_label: format!("{} {}", task.peers_connected, t(lang, "peers", "пірів", "пиров")).into(),
    }
}

/// Push both lists into Slint, keeping row order and cancel-confirm state.
fn refresh_downloads(ui: &AppWindow, st: &AppState) {
    let lang = st.lang;
    let confirm_id = st.confirm_cancel.as_ref().map(|(id, _)| id.as_str());
    let downloads: Vec<DownloadItem> = st
        .downloads
        .iter()
        .map(|task| download_item(task, lang, confirm_id == Some(task.id.as_str())))
        .collect();
    let torrents: Vec<TorrentItem> = st
        .torrents
        .iter()
        .filter(|task| task.status != "cancelled")
        .map(|task| torrent_item(task, lang))
        .collect();
    ui.set_downloads(ModelRc::new(VecModel::from(downloads)));
    ui.set_torrents(ModelRc::new(VecModel::from(torrents)));
}

fn status_of_torrent(status: &str) -> (String, i32, i32) {
    // (label, level, state)
    match status {
        "downloading" => ("Downloading".into(), 1, 1),
        "paused" => ("Paused".into(), 2, 2),
        "seeding" | "completed" => ("Seeding".into(), 3, 3),
        "failed" => ("Failed".into(), 4, 4),
        _ => ("Queued".into(), 0, 0),
    }
}

fn apply_torrent_details(ui: &AppWindow, details: &lumen_core::torrent::TorrentDetails, lang: i32) {
    let (mut status_label, status_level, state) = status_of_torrent(&details.status);
    status_label = match (details.status.as_str(), lang) {
        ("downloading", 1) => "Завантаження".into(),
        ("downloading", 2) => "Загрузка".into(),
        ("paused", 1) | ("paused", _) if lang == 1 => "Пауза".into(),
        ("paused", _) if lang == 2 => "Пауза".into(),
        ("seeding", 1) => "Роздача".into(),
        ("seeding", 2) => "Раздача".into(),
        ("completed", 1) => "Завершено".into(),
        ("completed", _) => "Завершено".into(),
        ("failed", 1) => "Помилка".into(),
        ("failed", 2) => "Ошибка".into(),
        ("queued", 1) => "У черзі".into(),
        ("queued", 2) => "В очереди".into(),
        _ => status_label,
    };
    let hash_short: String = details.info_hash.chars().take(16).collect();
    ui.set_details_name(details.name.clone().into());
    ui.set_details_subtitle(
        format!("{hash_short}… · {}", format_bytes(Some(details.total_size))).into(),
    );
    ui.set_details_status(status_label.into());
    ui.set_details_status_level(status_level);
    ui.set_details_torrent_state(state);
    let down = format_speed(details.download_speed as f64);
    let up = format_speed(details.upload_speed as f64);
    let peers_label = format!("{}/{} {}", details.peers_connected, details.peers_total, t(lang, "peers", "пірів", "пиров"));
    let mut stats = vec![peers_label];
    if !down.is_empty() {
        stats.push(format!("↓ {down}"));
    }
    if !up.is_empty() {
        stats.push(format!("↑ {up}"));
    }
    ui.set_details_stats(stats.join(" · ").into());
    let (av_label, av_level) = match details.av_status.as_str() {
        "clean" => (t(lang, "AV: Clean", "АВ: Чисто", "АВ: Чисто").to_string(), 1),
        "threat" => (t(lang, "AV: Threat", "АВ: Загроза", "АВ: Угроза").to_string(), 2),
        "scanning" => (t(lang, "AV: Scanning…", "АВ: Сканування…", "АВ: Сканирование…").to_string(), 3),
        _ => (String::new(), 0),
    };
    ui.set_details_av(av_label.into());
    ui.set_details_av_level(av_level);

    let files: Vec<TorrentFileData> = details
        .files
        .iter()
        .map(|file| {
            let name = file.path.rsplit('/').next().unwrap_or(&file.path).to_string();
            let priority_label = match file.priority {
                0 => t(lang, "Skip", "Пропустити", "Пропустить"),
                1 => t(lang, "Low", "Низький", "Низкий"),
                2 => t(lang, "Normal", "Звичайний", "Обычный"),
                _ => t(lang, "High", "Високий", "Высокий"),
            };
            TorrentFileData {
                index: file.index as i32,
                name: name.into(),
                size_label: format_bytes(Some(file.length)).into(),
                priority: file.priority.min(3) as i32,
                priority_label: priority_label.into(),
                progress: file.progress.clamp(0.0, 1.0) as f32,
                progress_label: format!("{}%", (file.progress * 100.0).round() as i64).into(),
            }
        })
        .collect();
    ui.set_details_files(ModelRc::new(VecModel::from(files)));

    let peers: Vec<TorrentPeerData> = details
        .peers
        .iter()
        .map(|peer| TorrentPeerData {
            ip: peer.ip.clone().into(),
            client: if peer.client.is_empty() {
                t(lang, "Unknown client", "Невідомий клієнт", "Неизвестный клиент").into()
            } else {
                peer.client.clone().into()
            },
            speeds: format!("↓ {} ↑ {}", format_speed(peer.download_speed as f64), format_speed(peer.upload_speed as f64)).into(),
            progress: format!("{}%", (peer.progress * 100.0).round() as i64).into(),
        })
        .collect();
    ui.set_details_peers(ModelRc::new(VecModel::from(peers)));
    ui.set_details_trackers(ModelRc::new(VecModel::from(
        details.trackers.iter().map(|t| slint::SharedString::from(t.clone())).collect::<Vec<_>>(),
    )));
}

/// Async task that keeps torrent details live while the dialog is open.
fn schedule_details_refresh(ui_weak: slint::Weak<AppWindow>, state: SharedState, task_id: String) {
    let rt = state.lock().unwrap().rt.clone();
    rt.spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(700)).await;
            let core = {
                let st = state.lock().unwrap();
                if st.selected_torrent.as_deref() != Some(task_id.as_str()) {
                    return;
                }
                st.core.clone()
            };
            let result = core.torrents.get_torrent_details(&task_id).await;
            let ui_weak = ui_weak.clone();
            let state = state.clone();
            let expected = task_id.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = ui_weak.upgrade() else { return };
                let st = state.lock().unwrap();
                if st.selected_torrent.as_deref() != Some(expected.as_str()) || !ui.get_details_open() {
                    return;
                }
                if let Ok(details) = result {
                    apply_torrent_details(&ui, &details, st.lang);
                }
            });
        }
    });
}

fn open_torrent_details(ui: &AppWindow, state: &SharedState, task_id: &str) {
    let (core, rt, lang) = {
        let mut st = state.lock().unwrap();
        st.selected_torrent = Some(task_id.to_string());
        (st.core.clone(), st.rt.clone(), st.lang)
    };
    ui.set_details_tab(0);
    let ui_weak = ui.as_weak();
    let shared = state.clone();
    let id = task_id.to_string();
    rt.spawn(async move {
        let result = core.torrents.get_torrent_details(&id).await;
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            match result {
                Ok(details) => {
                    apply_torrent_details(&ui, &details, lang);
                    ui.set_details_rendered(true);
                    ui.set_details_open(true);
                    schedule_details_refresh(ui.as_weak(), shared, id);
                }
                Err(error) => {
                    show_toast_weak(&ui.as_weak(), &shared, error);
                }
            }
        });
    });
}

fn populate_sources(ui: &AppWindow, st: &mut AppState) {
    let Some(group) = st.selected_group.clone() else {
        return;
    };
    let lang = st.lang;
    let count = group.sources.len();
    let mut parts: Vec<String> = Vec::new();
    if let Some(hint) = groups_hint(&group, lang) {
        parts.push(hint);
    }
    parts.push(sources_word(count, lang));
    parts.push(t(lang, "ranked by trust", "за рівнем довіри", "по уровню доверия").to_string());
    let subtitle = parts.join(" · ");

    let sources: Vec<SourceData> = group.sources.iter().map(|s| source_data(s, lang)).collect();
    ui.set_source_title(group.title.clone().into());
    ui.set_source_subtitle(subtitle.into());
    ui.set_source_has_warning(!group.has_official);
    ui.set_source_warning(
        t(
            lang,
            "No official source found. These are the available mirrors.",
            "Офіційного джерела не знайдено. Це доступні дзеркала.",
            "Официальный источник не найден. Это доступные зеркала.",
        )
        .into(),
    );
    ui.set_sources(ModelRc::new(VecModel::from(sources)));
}

/// Fetch favicons for the visible result hosts in the background and refresh
/// the cards as each icon arrives. Failures are silent (the UI keeps its
/// coloured category glyph).
fn request_group_icons(
    ui_weak: slint::Weak<AppWindow>,
    state: SharedState,
    hosts: Vec<String>,
    generation: u64,
) {
    let mut seen = std::collections::HashSet::new();
    let (to_fetch, rt, dir) = {
        let mut st = state.lock().unwrap();
        let mut to_fetch = Vec::new();
        for host in hosts {
            if !seen.insert(host.clone()) {
                continue;
            }
            if st.icon_cache.contains_key(&host) || st.icons_requested.contains(&host) {
                continue;
            }
            if to_fetch.len() >= 24 {
                break;
            }
            st.icons_requested.insert(host.clone());
            to_fetch.push(host);
        }
        (to_fetch, st.rt.clone(), st.icon_dir.clone())
    };
    for host in to_fetch {
        let ui_weak = ui_weak.clone();
        let state = state.clone();
        let dir = dir.clone();
        rt.spawn(async move {
            let Some(path) = lumen_core::icons::icon_for_host(&dir, &host).await else {
                return;
            };
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = ui_weak.upgrade() else { return };
                let mut st = state.lock().unwrap();
                if st.search_seq != generation {
                    return;
                }
                st.icon_cache.insert(host, path);
                refresh_tiles(&ui, &mut st);
            });
        });
    }
}

/// Rebuild the visible tile model from cached groups for the active category.
fn refresh_tiles(ui: &AppWindow, st: &mut AppState) {
    let lang = st.lang;
    let category = st.category;
    let icon_cache = st.icon_cache.clone();
    let visible: Vec<TileData> = st
        .groups
        .iter()
        .enumerate()
        .filter(|(_, group)| matches_category(category, &group.category))
        .filter_map(|(index, group)| tile_from_group(index, group, lang, &icon_cache))
        .collect();
    let visible_count = visible.len();
    let total = st.groups.len();
    let rows: Vec<TileRow> = visible
        .chunks(2)
        .map(|pair| TileRow {
            left: pair[0].clone(),
            right: pair.get(1).cloned().unwrap_or_else(|| pair[0].clone()),
            has_right: pair.len() > 1,
        })
        .collect();
    ui.set_tile_rows(ModelRc::new(VecModel::from(rows)));
    ui.set_result_count_label(
        match lang {
            1 => format!("Показано {visible_count} з {total}"),
            2 => format!("Показано {visible_count} из {total}"),
            _ => format!("Showing {visible_count} of {total}"),
        }
        .into(),
    );
    ui.set_results_state(if visible_count > 0 { 2 } else { 3 });
}

fn open_group(ui: &AppWindow, st: &mut AppState, index: i32) {
    let Some(group) = st.groups.get(index.max(0) as usize).cloned() else {
        return;
    };
    st.selected_group = Some(group);
    populate_sources(ui, st);
    ui.set_source_busy(-1);
    ui.set_source_rendered(true);
    ui.set_source_open(true);
}

fn show_toast_weak(ui: &slint::Weak<AppWindow>, state: &SharedState, message: String) {
    let state = state.clone();
    let ui = ui.clone();
    let _ = slint::invoke_from_event_loop(move || {
        let Some(ui) = ui.upgrade() else { return };
        let (seq, rt) = {
            let mut st = state.lock().unwrap();
            st.toast_seq += 1;
            (st.toast_seq, st.rt.clone())
        };
        ui.set_toast_text(message.into());
        ui.set_toast_visible(true);
        let ui_weak = ui.as_weak();
        let state_after = state.clone();
        rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(TOAST_VISIBLE_MS)).await;
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    if state_after.lock().unwrap().toast_seq == seq {
                        ui.set_toast_visible(false);
                    }
                }
            });
        });
    });
}

fn schedule_search(ui: &AppWindow, state: &SharedState, query: String, immediate: bool) {
    let query = query.trim().to_string();
    if query.is_empty() {
        let mut st = state.lock().unwrap();
        st.search_seq += 1;
        if let Some(task) = st.search_task.take() {
            task.abort();
        }
        st.groups.clear();
        st.selected_group = None;
        ui.set_tile_rows(ModelRc::new(VecModel::<TileRow>::from(Vec::new())));
        ui.set_result_count_label("".into());
        ui.set_error_message("".into());
        ui.set_results_state(0);
        return;
    }

    let (generation, rt) = {
        let mut st = state.lock().unwrap();
        st.search_seq += 1;
        if let Some(task) = st.search_task.take() {
            task.abort();
        }
        (st.search_seq, st.rt.clone())
    };

    let ui_weak = ui.as_weak();
    let shared = state.clone();
    let task = rt.spawn(async move {
        if !immediate {
            tokio::time::sleep(Duration::from_millis(SEARCH_DEBOUNCE_MS)).await;
        }

        // Show the loading skeleton once the request actually starts.
        {
            let ui_weak = ui_weak.clone();
            let shared = shared.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = ui_weak.upgrade() else { return };
                let st = shared.lock().unwrap();
                if st.search_seq != generation {
                    return;
                }
                ui.set_results_state(1);
                ui.set_error_message("".into());
            });
        }

        // Abort check: the previous request was cancelled if generation moved.
        let current = shared.lock().unwrap().search_seq == generation;
        if !current {
            return;
        }

        let result = lumen_core::search_with_status(query.clone(), None).await;

        let ui_weak = ui_weak.clone();
        let shared = shared.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = shared.lock().unwrap();
            if st.search_seq != generation {
                return;
            }
            match result {
                Ok((groups, _statuses)) => {
                    st.groups = groups;
                    st.selected_group = None;
                    refresh_tiles(&ui, &mut st);
                    let hosts: Vec<String> = st
                        .groups
                        .iter()
                        .filter_map(group_icon_host)
                        .collect();
                    // Persist history in the background; failures are non-fatal.
                    let core = st.core.clone();
                    let rt = st.rt.clone();
                    let count = st.groups.len() as i64;
                    // Release the state lock before spawning icon fetches, which
                    // take the same lock when they read the cache.
                    drop(st);
                    request_group_icons(ui.as_weak(), shared.clone(), hosts, generation);

                    let history_query = query.clone();
                    rt.spawn(async move {
                        let _ = core
                            .db
                            .save_search_history(&history_query, None, count)
                            .await;
                    });

                    // QA hook for deterministic screenshots of the source dialog.
                    if let Some(index) = std::env::var("LUMEN_QA_OPEN_GROUP")
                        .ok()
                        .and_then(|v| v.parse::<i32>().ok())
                    {
                        let mut st = shared.lock().unwrap();
                        open_group(&ui, &mut st, index);
                        if let Some(source_index) = std::env::var("LUMEN_QA_SOURCE_ACTION")
                            .ok()
                            .and_then(|v| v.parse::<i32>().ok())
                        {
                            drop(st);
                            handle_source_action(&ui, &shared, source_index);
                        }
                    }
                }
                Err(error) => {
                    st.groups.clear();
                    ui.set_tile_rows(ModelRc::new(VecModel::<TileRow>::from(Vec::new())));
                    ui.set_error_message(error.into());
                    ui.set_results_state(4);
                }
            }
        });
    });

    state.lock().unwrap().search_task = Some(task);
}

fn start_download_artifact(
    ui_weak: slint::Weak<AppWindow>,
    state: SharedState,
    artifact: ResolvedArtifact,
    fallback_title: String,
) {
    let (core, rt, save_dir) = {
        let st = state.lock().unwrap();
        (st.core.clone(), st.rt.clone(), st.download_dir.clone())
    };
    let title = if artifact.filename.trim().is_empty() {
        fallback_title
    } else {
        artifact.filename.clone()
    };
    let result_title = title.clone();
    rt.spawn(async move {
        let outcome = lumen_core::downloader::start_download(
            &core.downloads,
            artifact.url.clone(),
            title,
            Some(save_dir),
            Some(artifact),
            None,
        )
        .await;
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            ui.set_source_busy(-1);
            match outcome {
                Ok(task) => {
                    ui.set_source_open(false);
                    ui.set_risk_open(false);
                    let mut st = state.lock().unwrap();
                    // Events may have arrived before this closure runs; never
                    // overwrite a newer snapshot with the initial queued one.
                    if !st.downloads.iter().any(|t| t.id == task.id) {
                        st.downloads.insert(0, task.clone());
                    }
                    let lang = st.lang;
                    refresh_downloads(&ui, &st);
                    drop(st);
                    let message = match lang {
                        1 => format!("Завантаження: {result_title}"),
                        2 => format!("Загрузка: {result_title}"),
                        _ => format!("Downloading {result_title}"),
                    };
                    show_toast_weak(&ui.as_weak(), &state, message);
                }
                Err(error) => {
                    show_toast_weak(&ui.as_weak(), &state, error);
                }
            }
        });
    });
}

fn handle_source_action(ui: &AppWindow, state: &SharedState, index: i32) {
    let (source, core, rt, save_dir) = {
        let st = state.lock().unwrap();
        let Some(group) = st.selected_group.as_ref() else {
            return;
        };
        let Some(source) = group.sources.get(index.max(0) as usize).cloned() else {
            return;
        };
        ui.set_source_busy(index);
        (source, st.core.clone(), st.rt.clone(), st.download_dir.clone())
    };

    let ui_weak = ui.as_weak();
    let shared = state.clone();
    rt.spawn(async move {
        if source.url.starts_with("magnet:") {
            match lumen_core::torrent::torrent_start(
                &core.torrents,
                source.url.clone(),
                Some(save_dir),
            )
            .await
            {
                Ok(task_id) => {
                    let name = core
                        .torrents
                        .get_torrent_details(&task_id)
                        .await
                        .map(|details| details.name)
                        .unwrap_or_else(|_| "Torrent".to_string());
                    let list = core.torrents.get_all_torrents().await.unwrap_or_default();
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(ui) = ui_weak.upgrade() else { return };
                        ui.set_source_busy(-1);
                        ui.set_source_open(false);
                        if let Some(task) = list.into_iter().find(|t| t.id == task_id) {
                            let mut st = shared.lock().unwrap();
                            if !st.torrents.iter().any(|t| t.id == task.id) {
                                st.torrents.insert(0, task);
                            }
                        }
                        let st = shared.lock().unwrap();
                        refresh_downloads(&ui, &st);
                        let lang = st.lang;
                        drop(st);
                        let message = match lang {
                            1 => format!("Торрент додано: {name}"),
                            2 => format!("Торрент добавлен: {name}"),
                            _ => format!("Torrent added: {name}"),
                        };
                        show_toast_weak(&ui.as_weak(), &shared, message);
                    });
                }
                Err(error) => {
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(ui) = ui_weak.upgrade() else { return };
                        ui.set_source_busy(-1);
                        show_toast_weak(&ui.as_weak(), &shared, error);
                    });
                }
            }
            return;
        }

        let resolved = lumen_core::resolve_download(source.url.clone(), source.source.clone()).await;
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            match resolved {
                Ok(artifact) => {
                    if artifact.risk == "danger" {
                        let mut st = shared.lock().unwrap();
                        st.pending_danger = Some(artifact.clone());
                        ui.set_source_busy(-1);
                        ui.set_risk_filename(artifact.filename.into());
                        ui.set_risk_rendered(true);
                        ui.set_risk_open(true);
                    } else {
                        start_download_artifact(
                            ui.as_weak(),
                            shared.clone(),
                            artifact,
                            source.title.clone(),
                        );
                    }
                }
                Err(error) => {
                    ui.set_source_busy(-1);
                    show_toast_weak(&ui.as_weak(), &shared, error);
                }
            }
        });
    });
}

fn wire(ui: &AppWindow, state: &SharedState, tray: &slint::Weak<LumenTray>) {
    ui.on_quit_requested(|| {
        let _ = slint::quit_event_loop();
    });
    // Debounced live search on typing.
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_query_changed(move |query| {
            let Some(ui) = ui_weak.upgrade() else { return };
            schedule_search(&ui, &state, query.to_string(), false);
        });
    }
    // Immediate search on Enter or the Search button.
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_search_requested(move |query, _category| {
            let Some(ui) = ui_weak.upgrade() else { return };
            schedule_search(&ui, &state, query.to_string(), true);
        });
    }
    // Category pills filter the cached result set without another request.
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_category_picked(move |category| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            if st.category == category {
                return;
            }
            st.category = category;
            if !st.groups.is_empty() {
                refresh_tiles(&ui, &mut st);
            }
        });
    }
    // Tile click opens the source picker.
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_open_group(move |index| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            open_group(&ui, &mut st, index);
        });
    }
    // Quick download: pick the best non-dangerous source and start it
    // directly; dangerous artifacts still go through the risk dialog.
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_quick_download(move |index| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let source_index = {
                let mut st = state.lock().unwrap();
                let Some(group) = st.groups.get(index.max(0) as usize).cloned() else {
                    return;
                };
                if group.sources.is_empty() {
                    return;
                }
                let source_index = group
                    .sources
                    .iter()
                    .position(|source| source.risk != "danger")
                    .unwrap_or(0) as i32;
                st.selected_group = Some(group);
                source_index
            };
            handle_source_action(&ui, &state, source_index);
        });
    }
    // Source action: resolve and download, or add a magnet torrent.
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_source_action(move |index| {
            let Some(ui) = ui_weak.upgrade() else { return };
            handle_source_action(&ui, &state, index);
        });
    }
    // Risk dialog confirm/cancel.
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_risk_confirm(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let (artifact, title) = {
                let mut st = state.lock().unwrap();
                let artifact = st.pending_danger.take();
                let title = st
                    .selected_group
                    .as_ref()
                    .and_then(|g| g.sources.first())
                    .map(|s| s.title.clone())
                    .unwrap_or_else(|| "download".to_string());
                (artifact, title)
            };
            let Some(artifact) = artifact else { return };
            ui.set_risk_open(false);
            start_download_artifact(ui.as_weak(), state.clone(), artifact, title);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_risk_cancel(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            state.lock().unwrap().pending_danger = None;
            ui.set_risk_open(false);
        });
    }
    // Language switch: relabel tiles and any open source dialog, persist setting.
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        let tray_weak = tray.clone();
        ui.on_lang_changed(move |lang| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.lang = lang;
            st.settings.language = AppSettings::language_code(lang).to_string();
            if let Some(tray) = tray_weak.upgrade() {
                tray.set_lang(lang);
            }
            let core = st.core.clone();
            let rt = st.rt.clone();
            let code = lang_code(lang).to_string();
            rt.spawn(async move {
                let _ = core.db.set_setting("language", &code).await;
            });
            reproject_language(&ui, &mut st);
        });
    }

    // ── Downloads ────────────────────────────────────────────────────────
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_pause_download(move |id| {
            let (core, rt, lang) = {
                let st = state.lock().unwrap();
                (st.core.clone(), st.rt.clone(), st.lang)
            };
            let ui_weak = ui_weak.clone();
            let shared = state.clone();
            let id = id.to_string();
            rt.spawn(async move {
                let result = lumen_core::downloader::pause_download(&core.downloads, id.clone()).await;
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    if let Err(error) = result {
                        let msg = match lang { 1 => format!("Не вдалося поставити на паузу: {error}"), 2 => format!("Не удалось поставить на паузу: {error}"), _ => format!("Could not pause: {error}") };
                        show_toast_weak(&ui.as_weak(), &shared, msg);
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_resume_download(move |id| {
            let (core, rt, lang) = {
                let mut st = state.lock().unwrap();
                st.confirm_cancel = None;
                (st.core.clone(), st.rt.clone(), st.lang)
            };
            let ui_weak = ui_weak.clone();
            let shared = state.clone();
            let id = id.to_string();
            rt.spawn(async move {
                let result = lumen_core::downloader::resume_download(&core.downloads, id.clone()).await;
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    if let Err(error) = result {
                        let msg = match lang { 1 => format!("Не вдалося продовжити: {error}"), 2 => format!("Не удалось продолжить: {error}"), _ => format!("Could not resume: {error}") };
                        show_toast_weak(&ui.as_weak(), &shared, msg);
                    }
                });
            });
        });
    }
    // Cancel uses an inline two-step confirmation: first click arms for 4 s.
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_cancel_download(move |id| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let id = id.to_string();
            let (confirmed, rt) = {
                let mut st = state.lock().unwrap();
                let already = st
                    .confirm_cancel
                    .as_ref()
                    .map(|(armed, _)| armed == &id)
                    .unwrap_or(false);
                if already {
                    st.confirm_cancel = None;
                    (true, st.rt.clone())
                } else {
                    st.confirm_seq += 1;
                    let seq = st.confirm_seq;
                    st.confirm_cancel = Some((id.clone(), seq));
                    let rt = st.rt.clone();
                    refresh_downloads(&ui, &st);
                    drop(st);
                    // Expire the confirmation after 4 seconds.
                    let ui_weak = ui.as_weak();
                    let shared = state.clone();
                    let timed_id = id.clone();
                    rt.spawn(async move {
                        tokio::time::sleep(Duration::from_millis(CONFIRM_CANCEL_MS)).await;
                        let _ = slint::invoke_from_event_loop(move || {
                            let Some(ui) = ui_weak.upgrade() else { return };
                            let mut st = shared.lock().unwrap();
                            if st.confirm_cancel.as_ref().map(|(armed, s)| armed == &timed_id && *s == seq).unwrap_or(false) {
                                st.confirm_cancel = None;
                                refresh_downloads(&ui, &st);
                            }
                        });
                    });
                    (false, rt)
                }
            };
            if !confirmed {
                return;
            }
            {
                let st = state.lock().unwrap();
                refresh_downloads(&ui, &st);
            }
            let (core, lang) = {
                let st = state.lock().unwrap();
                (st.core.clone(), st.lang)
            };
            let ui_weak = ui.as_weak();
            let shared = state.clone();
            rt.spawn(async move {
                let result = lumen_core::downloader::cancel_download(&core.downloads, id.clone()).await;
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    if let Err(error) = result {
                        let msg = match lang { 1 => format!("Не вдалося скасувати: {error}"), 2 => format!("Не удалось отменить: {error}"), _ => format!("Could not cancel: {error}") };
                        show_toast_weak(&ui.as_weak(), &shared, msg);
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_delete_download(move |id| {
            let (core, rt, lang) = {
                let st = state.lock().unwrap();
                (st.core.clone(), st.rt.clone(), st.lang)
            };
            let ui_weak = ui_weak.clone();
            let shared = state.clone();
            let id = id.to_string();
            rt.spawn(async move {
                let result = lumen_core::downloader::delete_download(&core.downloads, id.clone()).await;
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    if let Err(error) = result {
                        let msg = match lang { 1 => format!("Не вдалося видалити: {error}"), 2 => format!("Не удалось удалить: {error}"), _ => format!("Could not delete: {error}") };
                        show_toast_weak(&ui.as_weak(), &shared, msg);
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_show_download(move |id| {
            let path = download_path(&state, id.as_str());
            let Some(path) = path else { return };
            let ui = ui_weak.upgrade();
            if let Some(ui) = ui {
                if let Err(error) = native::reveal_path(std::path::Path::new(&path)) {
                    show_toast_weak(&ui.as_weak(), &state, error);
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_open_download(move |id| {
            let path = download_path(&state, id.as_str());
            let Some(path) = path else { return };
            let ui = ui_weak.upgrade();
            if let Some(ui) = ui {
                if let Err(error) = native::open_path(std::path::Path::new(&path)) {
                    show_toast_weak(&ui.as_weak(), &state, error);
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_open_downloads_folder(move || {
            let dir = effective_download_dir(&state.lock().unwrap().settings);
            if let Some(ui) = ui_weak.upgrade() {
                if let Err(error) = native::open_download_folder(std::path::Path::new(&dir)) {
                    show_toast_weak(&ui.as_weak(), &state, error);
                }
            }
        });
    }

    // ── Torrents ─────────────────────────────────────────────────────────
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_pause_torrent(move |id| {
            let (core, rt, lang) = {
                let st = state.lock().unwrap();
                (st.core.clone(), st.rt.clone(), st.lang)
            };
            let ui_weak = ui_weak.clone();
            let shared = state.clone();
            let id = id.to_string();
            rt.spawn(async move {
                let result = core.torrents.pause_torrent(&id).await;
                let list = if result.is_ok() {
                    Some(core.torrents.get_all_torrents().await.unwrap_or_default())
                } else {
                    None
                };
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            let mut st = shared.lock().unwrap();
                            if let Some(list) = list {
                                for task in list {
                                    st.put_torrent(task);
                                }
                            }
                            refresh_downloads(&ui, &st);
                        }
                        Err(error) => {
                            let msg = match lang { 1 => format!("Не вдалося поставити на паузу: {error}"), 2 => format!("Не удалось поставить на паузу: {error}"), _ => format!("Could not pause: {error}") };
                            show_toast_weak(&ui.as_weak(), &shared, msg);
                        }
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_resume_torrent(move |id| {
            let (core, rt, lang) = {
                let st = state.lock().unwrap();
                (st.core.clone(), st.rt.clone(), st.lang)
            };
            let ui_weak = ui_weak.clone();
            let shared = state.clone();
            let id = id.to_string();
            rt.spawn(async move {
                let result = core.torrents.resume_torrent(&id).await;
                let list = if result.is_ok() {
                    Some(core.torrents.get_all_torrents().await.unwrap_or_default())
                } else {
                    None
                };
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            let mut st = shared.lock().unwrap();
                            if let Some(list) = list {
                                for task in list {
                                    st.put_torrent(task);
                                }
                            }
                            refresh_downloads(&ui, &st);
                        }
                        Err(error) => {
                            let msg = match lang { 1 => format!("Не вдалося продовжити: {error}"), 2 => format!("Не удалось продолжить: {error}"), _ => format!("Could not resume: {error}") };
                            show_toast_weak(&ui.as_weak(), &shared, msg);
                        }
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_remove_torrent(move |id| {
            let (core, rt, lang) = {
                let st = state.lock().unwrap();
                (st.core.clone(), st.rt.clone(), st.lang)
            };
            let ui_weak = ui_weak.clone();
            let shared = state.clone();
            let id = id.to_string();
            rt.spawn(async move {
                let result = core.torrents.cancel_torrent(&id, false).await;
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            let mut st = shared.lock().unwrap();
                            st.torrents.retain(|task| task.id != id);
                            st.torrent_notified.retain(|(task_id, _)| task_id != &id);
                            if st.selected_torrent.as_deref() == Some(id.as_str()) {
                                st.selected_torrent = None;
                                ui.set_details_open(false);
                            }
                            refresh_downloads(&ui, &st);
                        }
                        Err(error) => {
                            let msg = match lang { 1 => format!("Не вдалося видалити: {error}"), 2 => format!("Не удалось удалить: {error}"), _ => format!("Could not remove: {error}") };
                            show_toast_weak(&ui.as_weak(), &shared, msg);
                        }
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_open_torrent_details(move |id| {
            let Some(ui) = ui_weak.upgrade() else { return };
            open_torrent_details(&ui, &state, id.as_str());
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_details_tab_picked(move |tab| {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_details_tab(tab.clamp(0, 2));
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_details_pause(move || {
            let task_id = state.lock().unwrap().selected_torrent.clone();
            if let Some(ui) = ui_weak.upgrade() {
                if let Some(task_id) = task_id {
                    ui.invoke_pause_torrent(task_id.into());
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_details_resume(move || {
            let task_id = state.lock().unwrap().selected_torrent.clone();
            if let Some(ui) = ui_weak.upgrade() {
                if let Some(task_id) = task_id {
                    ui.invoke_resume_torrent(task_id.into());
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_details_cancel(move || {
            let task_id = state.lock().unwrap().selected_torrent.clone();
            if let Some(ui) = ui_weak.upgrade() {
                if let Some(task_id) = task_id {
                    ui.invoke_remove_torrent(task_id.into());
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_details_priority(move |file_index, priority| {
            let (task_id, core, rt) = {
                let st = state.lock().unwrap();
                (st.selected_torrent.clone(), st.core.clone(), st.rt.clone())
            };
            let Some(task_id) = task_id else { return };
            let ui_weak = ui_weak.clone();
            let shared = state.clone();
            rt.spawn(async move {
                let _ = core
                    .torrents
                    .set_file_priority(&task_id, file_index.max(0) as usize, priority.clamp(0, 3) as u8)
                    .await;
                let details = core.torrents.get_torrent_details(&task_id).await;
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    let st = shared.lock().unwrap();
                    if let Ok(details) = details {
                        apply_torrent_details(&ui, &details, st.lang);
                    }
                });
            });
        });
    }

    // ── Background tick: pick up pending toast notifications from events ──
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_background_tick(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let (toast, dirty) = {
                let mut st = state.lock().unwrap();
                let toast = st.pending_toast.take();
                let dirty = toast.is_some();
                if dirty {
                    refresh_downloads(&ui, &st);
                }
                (toast, dirty)
            };
            let _ = dirty;
            if let Some(message) = toast {
                show_toast_weak(&ui.as_weak(), &state, message);
            }
        });
    }

    // ── Drivers / updates / inventory / history (Stage 5) ─────────────────
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_view_changed(move |view| {
            let Some(ui) = ui_weak.upgrade() else { return };
            handle_view_changed(&ui, &state, view);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_tab_picked(move |tab| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let tab = tab.clamp(0, 2);
            let needs_devices = {
                let mut st = state.lock().unwrap();
                st.driver_tab = tab;
                ui.set_driver_tab(tab);
                !st.driver_devices_loaded && !st.driver_devices_loading
            };
            if needs_devices {
                refresh_driver_devices(ui.as_weak(), state.clone());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_query_changed(move |query| {
            let Some(_ui) = ui_weak.upgrade() else { return };
            state.lock().unwrap().driver_query = query.to_string();
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_search(move |query| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let target = if query.trim().is_empty() {
                state.lock().unwrap().driver_query.clone()
            } else {
                query.to_string()
            };
            start_driver_search(ui.as_weak(), state.clone(), target);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_example_picked(move |query| {
            let Some(ui) = ui_weak.upgrade() else { return };
            ui.set_driver_query(query.clone());
            start_driver_search(ui.as_weak(), state.clone(), query.to_string());
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_devices_refresh(move || {
            refresh_driver_devices(ui_weak.clone(), state.clone());
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_device_filter_changed(move |filter| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.driver_device_filter = filter.to_string();
            apply_drivers_view(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_device_search(move |hardware_id| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let target = hardware_id.trim().to_string();
            if target.is_empty() {
                return;
            }
            {
                let mut st = state.lock().unwrap();
                st.driver_tab = 0;
                st.driver_query = target.clone();
                ui.set_driver_tab(0);
                ui.set_driver_query(target.clone().into());
            }
            start_driver_search(ui.as_weak(), state.clone(), target);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_device_picked(move |index| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.driver_selected_device = Some(index.max(0) as usize);
            apply_drivers_view(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_class_picked(move |key| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.driver_class_filter = key.to_string();
            apply_drivers_view(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_copy_id(move |text| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let text = text.to_string();
            if text.is_empty() {
                return;
            }
            let lang = state.lock().unwrap().lang;
            let message = match copy_to_clipboard(&text) {
                Ok(()) => t(lang, "Hardware ID copied", "ID обладнання скопійовано", "ID оборудования скопирован").to_string(),
                Err(error) => format!(
                    "{}: {error}",
                    t(lang, "Could not copy", "Не вдалося скопіювати", "Не удалось скопировать")
                ),
            };
            show_toast_weak(&ui.as_weak(), &state, message);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_download(move |index| {
            let Some(ui) = ui_weak.upgrade() else { return };
            handle_driver_download(&ui, &state, index);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_install(move |index| {
            let Some(ui) = ui_weak.upgrade() else { return };
            request_driver_install(&ui, &state, index);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_install_confirm(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            confirm_driver_install(&ui, &state);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_driver_install_closed(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let phase = state.lock().unwrap().install_phase;
            if phase == 1 || phase == 4 {
                return;
            }
            ui.set_driver_install_open(false);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_updates_refresh(move || {
            refresh_updates(ui_weak.clone(), state.clone());
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_updates_filter_changed(move |filter| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.updates_filter = filter.to_string();
            apply_updates_view(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_updates_copy_command(move |command| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let command = command.to_string();
            if command.is_empty() {
                return;
            }
            let lang = state.lock().unwrap().lang;
            let message = match copy_to_clipboard(&command) {
                Ok(()) => match lang {
                    1 => "Команду скопійовано".to_string(),
                    2 => "Команда скопирована".to_string(),
                    _ => "Command copied".to_string(),
                },
                Err(error) => format!(
                    "{}: {error}",
                    t(lang, "Could not copy", "Не вдалося скопіювати", "Не удалось скопировать")
                ),
            };
            show_toast_weak(&ui.as_weak(), &state, message);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_updates_install_one(move |name, command| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let command = command.to_string();
            if command.trim().is_empty() {
                return;
            }
            open_updates_install(&ui, &state, vec![(name.to_string(), command)]);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_updates_install_all(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let pending: Vec<(String, String)> = {
                let st = state.lock().unwrap();
                let needle = st.updates_filter.trim().to_lowercase();
                st.updates
                    .as_ref()
                    .map(|result| {
                        result
                            .updates
                            .iter()
                            .filter(|update| update_matches(update, &needle))
                            .filter_map(|update| {
                                let command = update.update_command.clone()?;
                                if command.trim().is_empty() {
                                    None
                                } else {
                                    Some((update.name.clone(), command))
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
            if pending.is_empty() {
                let lang = state.lock().unwrap().lang;
                show_toast_weak(
                    &ui.as_weak(),
                    &state,
                    t(lang, "No updatable packages", "Немає пакетів для оновлення", "Нет пакетов для обновления").to_string(),
                );
                return;
            }
            open_updates_install(&ui, &state, pending);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_updates_install_confirm(move |password| {
            let Some(ui) = ui_weak.upgrade() else { return };
            confirm_updates_install(&ui, &state, password.to_string());
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_updates_install_closed(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            if st.updates_install_running {
                return;
            }
            st.updates_install_open = false;
            st.updates_pending.clear();
            st.updates_install_error.clear();
            apply_updates_install_dialog(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_installed_refresh(move || {
            refresh_inventory(ui_weak.clone(), state.clone());
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_installed_filter_changed(move |filter| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.inventory_filter = filter.to_string();
            st.inventory_visible = 250;
            apply_inventory_view(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_installed_source_picked(move |key| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.inventory_source = key.to_string();
            st.inventory_visible = 250;
            apply_inventory_view(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_installed_show_more(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.inventory_visible += 250;
            apply_inventory_view(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_installed_sort_picked(move |sort| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.inventory_sort = sort.clamp(0, 3);
            apply_inventory_view(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_installed_picked(move |key| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.inventory_selected = Some(key.to_string());
            apply_inventory_view(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_installed_copy(move |text| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let text = text.to_string();
            if text.is_empty() {
                return;
            }
            let lang = state.lock().unwrap().lang;
            let message = match copy_to_clipboard(&text) {
                Ok(()) => t(lang, "Copied to clipboard", "Скопійовано в буфер", "Скопировано в буфер").to_string(),
                Err(error) => format!(
                    "{}: {error}",
                    t(lang, "Could not copy", "Не вдалося скопіювати", "Не удалось скопировать")
                ),
            };
            show_toast_weak(&ui.as_weak(), &state, message);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_installed_open_location(move |location| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let location = location.to_string();
            let path = std::path::Path::new(&location);
            if location.trim().is_empty() || !path.exists() {
                let lang = state.lock().unwrap().lang;
                show_toast_weak(
                    &ui.as_weak(),
                    &state,
                    t(lang, "Installation folder not found", "Теку встановлення не знайдено", "Папка установки не найдена").to_string(),
                );
                return;
            }
            if let Err(error) = open::that_detached(path) {
                show_toast_weak(&ui.as_weak(), &state, format!("{error}"));
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_history_refresh(move || {
            refresh_history(ui_weak.clone(), state.clone());
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_history_picked(move |query| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let query = query.to_string();
            ui.set_current_view(0);
            ui.set_query(query.clone().into());
            schedule_search(&ui, &state, query, true);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_history_clear(move || {
            clear_history(ui_weak.clone(), state.clone());
        });
    }

    // ── Settings & auto-update (Stage 6) ─────────────────────────────────
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_settings_save(
            move |dir, concurrency, auto_open, ytdlp_path, gallerydl_path, searxng_url| {
                let Some(ui) = ui_weak.upgrade() else { return };
                save_settings(
                    &ui,
                    &state,
                    dir.to_string(),
                    concurrency,
                    auto_open,
                    ytdlp_path.to_string(),
                    gallerydl_path.to_string(),
                    searxng_url.to_string(),
                );
            },
        );
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_settings_install_ytdlp(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let (rt, shared) = {
                let st = state.lock().unwrap();
                (st.rt.clone(), state.clone())
            };
            let ui_weak2 = ui.as_weak();
            let shared2 = shared.clone();
            rt.spawn(async move {
                let result = lumen_core::ytdlp::download_binary().await;
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak2.upgrade() else { return };
                    let st = shared2.lock().unwrap();
                    let lang = st.lang;
                    let message = match result {
                        Ok(path) => format!(
                            "{}: {}",
                            t(lang, "yt-dlp installed", "yt-dlp встановлено", "yt-dlp установлен"),
                            path.display()
                        ),
                        Err(error) => format!(
                            "{}: {error}",
                            t(lang, "Could not install yt-dlp", "Не вдалося встановити yt-dlp", "Не удалось установить yt-dlp")
                        ),
                    };
                    apply_settings_view(&ui, &st);
                    drop(st);
                    show_toast_weak(&ui.as_weak(), &shared2, message);
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_settings_reset(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            reset_settings(&ui, &state);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_settings_check_updates(move || {
            check_updates(ui_weak.clone(), state.clone(), true);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_settings_open_about(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            {
                let st = state.lock().unwrap();
                apply_settings_view(&ui, &st);
            }
            ui.set_dialog_rendered(true);
            ui.set_dialog_open(true);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_settings_open_dir(move || {
            let dir = {
                let st = state.lock().unwrap();
                let draft = st.settings_draft_dir.trim();
                if draft.is_empty() {
                    effective_download_dir(&st.settings)
                } else {
                    draft.to_string()
                }
            };
            if let Some(ui) = ui_weak.upgrade() {
                if let Err(error) = native::open_download_folder(std::path::Path::new(&dir)) {
                    show_toast_weak(&ui.as_weak(), &state, error);
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_settings_browse_dir(move || {
            let (rt, lang, start) = {
                let st = state.lock().unwrap();
                let draft = st.settings_draft_dir.trim();
                let start = if draft.is_empty() {
                    effective_download_dir(&st.settings)
                } else {
                    draft.to_string()
                };
                (st.rt.clone(), st.lang, start)
            };
            let ui_weak = ui_weak.clone();
            let shared = state.clone();
            rt.spawn(async move {
                let title = match lang {
                    1 => "Виберіть теку завантажень",
                    2 => "Выберите папку загрузок",
                    _ => "Choose download folder",
                };
                let picked = native::pick_folder(std::path::Path::new(&start), title).await;
                let Some(path) = picked else { return };
                let dir = path.to_string_lossy().to_string();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    {
                        let mut st = shared.lock().unwrap();
                        st.settings_draft_dir = dir.clone();
                        apply_settings_view(&ui, &st);
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_update_install(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            install_update(&ui, &state);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_update_closed(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            if st.update_installing {
                return;
            }
            st.update_dialog_open = false;
            apply_update_dialog(&ui, &st);
        });
    }
}

fn download_path(state: &SharedState, id: &str) -> Option<String> {
    let st = state.lock().unwrap();
    st.downloads
        .iter()
        .find(|task| task.id == id)
        .map(|task| task.path.clone())
}

fn effective_download_dir(settings: &AppSettings) -> String {
    let dir = settings.download_dir.trim();
    if dir.is_empty() {
        lumen_core::downloader::default_download_dir()
    } else {
        dir.to_string()
    }
}

// ── Stage 5: drivers, updates, inventory, history ─────────────────────────

fn trim_install_log(log: &mut Vec<String>) {
    const MAX_INSTALL_LOG_LINES: usize = 1000;
    if log.len() > MAX_INSTALL_LOG_LINES {
        let overflow = log.len() - MAX_INSTALL_LOG_LINES;
        log.drain(0..overflow);
    }
}

fn driver_examples_for(platform: &PlatformInfo) -> Vec<String> {
    match platform.platform {
        Platform::Windows => vec![
            "PCI\\VEN_8086&DEV_1901".to_string(),
            "USB\\VID_046D&PID_C52B".to_string(),
            "HDAUDIO\\FUNC_01".to_string(),
        ],
        Platform::Linux => vec![
            "PCI\\VEN_10DE&DEV_1F95".to_string(),
            "10DE".to_string(),
        ],
        _ => Vec::new(),
    }
}

fn driver_subtitle(platform: &PlatformInfo, lang: i32) -> String {
    match platform.platform {
        Platform::Windows => t(
            lang,
            "Direct downloads of official drivers from the Microsoft Update Catalog without leaving the app",
            "Пряме завантаження офіційних драйверів із Microsoft Update Catalog без виходу із застосунку",
            "Прямая загрузка официальных драйверов из Microsoft Update Catalog без выхода из приложения",
        )
        .to_string(),
        Platform::Linux => match lang {
            1 => format!(
                "Пакети з репозиторіїв вашого дистрибутива ({}). Встановлення — у застосунку, від імені адміністратора.",
                platform.driver_source
            ),
            2 => format!(
                "Пакеты из репозиториев вашего дистрибутива ({}). Установка — в приложении, от имени администратора.",
                platform.driver_source
            ),
            _ => format!(
                "Packages from your distribution repositories ({}). Installation is done in the app, as administrator.",
                platform.driver_source
            ),
        },
        _ => match lang {
            1 => format!(
                "Центр драйверів не має джерела для платформи {}.",
                platform.platform_label
            ),
            2 => format!(
                "Центр драйверов не имеет источника для платформы {}.",
                platform.platform_label
            ),
            _ => format!(
                "The driver centre has no source for platform {}.",
                platform.platform_label
            ),
        },
    }
}

fn driver_placeholder(platform: &PlatformInfo, lang: i32) -> String {
    match platform.platform {
        Platform::Windows => t(
            lang,
            "Enter a hardware ID (for example: PCI\\VEN_8086&DEV_1901 or VEN_10DE)...",
            "Введіть ID обладнання (наприклад: PCI\\VEN_8086&DEV_1901 або VEN_10DE)...",
            "Введите ID оборудования (например: PCI\\VEN_8086&DEV_1901 или VEN_10DE)...",
        )
        .to_string(),
        Platform::Linux => t(
            lang,
            "Enter a device PCI ID (for example: PCI\\VEN_10DE&DEV_1F95 or 10DE)...",
            "Введіть PCI-ідентифікатор пристрою (наприклад: PCI\\VEN_10DE&DEV_1F95 або 10DE)...",
            "Введите PCI-идентификатор устройства (например: PCI\\VEN_10DE&DEV_1F95 или 10DE)...",
        )
        .to_string(),
        _ => t(
            lang,
            "Enter a hardware ID...",
            "Введіть ID обладнання...",
            "Введите ID оборудования...",
        )
        .to_string(),
    }
}

/// Broad category used to colour and filter devices in the driver centre.
fn device_class_key(class: &str) -> &'static str {
    let lower = class.to_lowercase();
    if lower.contains("display") || lower.contains("graphics") || lower.contains("3d") || lower.contains("video") {
        "display"
    } else if lower.contains("audio") || lower.contains("sound") || lower.contains("media") || lower.contains("multimedia") {
        "audio"
    } else if lower.contains("network") || lower.contains("ethernet") || lower.contains("wifi") || lower.contains("wireless") || lower.contains("bluetooth") || lower.contains("net") {
        "network"
    } else if lower.contains("storage") || lower.contains("disk") || lower.contains("nvme") || lower.contains("scsi") || lower.contains("usb") || lower.contains("hdc") {
        "storage"
    } else if lower.contains("input") || lower.contains("keyboard") || lower.contains("mouse") || lower.contains("hid") {
        "input"
    } else {
        "other"
    }
}

fn device_class_tone(class: &str) -> i32 {
    match device_class_key(class) {
        "display" => 0,
        "audio" => 1,
        "network" => 2,
        "storage" => 3,
        "input" => 4,
        _ => 5,
    }
}

fn device_data(dev: &DeviceItem, index: usize, lang: i32) -> DeviceData {
    let hardware_id = dev.hardware_ids.first().cloned().unwrap_or_default();
    let manufacturer = if dev.manufacturer.trim().is_empty() {
        "—".to_string()
    } else {
        dev.manufacturer.clone()
    };
    let hardware_label = if hardware_id.is_empty() {
        t(lang, "No ID", "ID відсутній", "ID отсутствует").to_string()
    } else {
        hardware_id
    };
    let version = dev.driver_version.trim().to_string();
    let has_version = !version.is_empty() && version != "N/A";
    DeviceData {
        index: index as i32,
        name: dev.name.clone().into(),
        class_label: dev.class.clone().into(),
        class_tone: device_class_tone(&dev.class),
        manufacturer: manufacturer.into(),
        hardware_id: hardware_label.into(),
        all_ids: dev.hardware_ids.join("\n").into(),
        driver_version: if has_version { version } else { "—".to_string() }.into(),
        has_driver_version: has_version,
        is_problem: dev.is_problem,
        status_label: if dev.is_problem {
            t(lang, "Action needed", "Потрібна дія", "Требуется действие").into()
        } else {
            t(lang, "Working", "Працює", "Работает").into()
        },
        has_id: !dev.hardware_ids.is_empty(),
    }
}

fn device_matches(dev: &DeviceItem, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    dev.name.to_lowercase().contains(needle)
        || dev.class.to_lowercase().contains(needle)
        || dev.manufacturer.to_lowercase().contains(needle)
        || dev.hardware_ids
            .iter()
            .any(|id| id.to_lowercase().contains(needle))
}

fn driver_data(index: usize, driver: &DriverDetail, lang: i32, platform: &PlatformInfo) -> DriverData {
    let mut meta = Vec::new();
    if !driver.version.trim().is_empty() && driver.version.trim() != "n/a" {
        meta.push(format!(
            "{}: {}",
            t(lang, "Version", "Версія", "Версия"),
            driver.version
        ));
    }
    if !driver.last_updated.trim().is_empty() {
        meta.push(format!(
            "{}: {}",
            t(lang, "Date", "Дата", "Дата"),
            driver.last_updated
        ));
    }
    if !driver.size_str.trim().is_empty() {
        meta.push(format!(
            "{}: {}",
            t(lang, "Size", "Розмір", "Размер"),
            driver.size_str
        ));
    }
    let can_install = platform.platform == Platform::Linux && platform.available;
    let products = if !driver.products.trim().is_empty() {
        driver.products.clone()
    } else if platform.platform == Platform::Windows {
        t(lang, "All Windows versions", "Усі версії Windows", "Все версии Windows").to_string()
    } else {
        "Linux".to_string()
    };
    let action_label = if can_install {
        t(lang, "Download", "Завантажити", "Скачать")
    } else {
        t(lang, "Download to app", "Завантажити в застосунок", "Скачать в приложение")
    };
    DriverData {
        index: index as i32,
        title: driver.title.clone().into(),
        best: index == 0,
        trust_level: trust_index(driver.trust),
        trust_label: trust_label(driver.trust, lang).into(),
        source_label: driver.source.clone().into(),
        risk_label: risk_label(&driver.risk, lang).into(),
        risk_level: risk_index(&driver.risk),
        meta: meta.join(" · ").into(),
        products: products.into(),
        classification: driver.classification.clone().into(),
        has_url: !driver.download_urls.is_empty(),
        can_install,
        action_label: action_label.into(),
    }
}

fn driver_results_label(count: usize, lang: i32) -> String {
    match lang {
        1 => format!("Знайдено драйверів ({count})"),
        2 => format!("Найдено драйверов ({count})"),
        _ => format!("Found drivers ({count})"),
    }
}

fn driver_error_text(lang: i32, st: &AppState) -> String {
    if st.driver_not_found {
        return t(
            lang,
            "No drivers found for this Hardware ID.",
            "Драйверів для цього Hardware ID не знайдено.",
            "Драйверов для этого Hardware ID не найдено.",
        )
        .to_string();
    }
    match &st.driver_error_raw {
        Some(error) => format!(
            "{}: {error}",
            t(
                lang,
                "Driver search failed",
                "Помилка під час пошуку драйверів",
                "Ошибка при поиске драйверов"
            )
        ),
        None => String::new(),
    }
}

fn apply_drivers_view(ui: &AppWindow, st: &AppState) {
    let lang = st.lang;
    ui.set_driver_tab(st.driver_tab);
    ui.set_driver_subtitle(driver_subtitle(&st.platform, lang).into());
    ui.set_driver_placeholder(driver_placeholder(&st.platform, lang).into());
    ui.set_driver_devices_loading(st.driver_devices_loading);
    let needle = st.driver_device_filter.trim().to_lowercase();
    let class_filter = st.driver_class_filter.as_str();
    let unknown: Vec<DeviceData> = st
        .driver_devices
        .iter()
        .enumerate()
        .filter(|(_, dev)| dev.is_problem)
        .map(|(index, dev)| device_data(dev, index, lang))
        .collect();
    let filtered: Vec<DeviceData> = st
        .driver_devices
        .iter()
        .enumerate()
        .filter(|(_, dev)| device_matches(dev, &needle))
        .filter(|(_, dev)| class_filter == "all" || device_class_key(&dev.class) == class_filter)
        .map(|(index, dev)| device_data(dev, index, lang))
        .collect();
    let filtered_indices: Vec<usize> = filtered.iter().map(|data| data.index as usize).collect();
    ui.set_driver_unknown_count(unknown.len() as i32);
    ui.set_driver_device_count(st.driver_devices.len() as i32);
    ui.set_driver_unknown(ModelRc::new(VecModel::from(unknown)));
    ui.set_driver_devices(ModelRc::new(VecModel::from(filtered)));

    // Category chips with counts (all / display / audio / network / storage /
    // input / other). Counts respect the text filter but not the class filter.
    let text_filtered: Vec<&DeviceItem> = st
        .driver_devices
        .iter()
        .filter(|dev| device_matches(dev, &needle))
        .collect();
    let mut chips = vec![SourceChipData {
        key: "all".into(),
        label: t(lang, "All", "Усі", "Все").into(),
        count: text_filtered.len() as i32,
        active: class_filter == "all",
    }];
    for (key, en, uk, ru) in [
        ("display", "Display", "Дисплей", "Дисплей"),
        ("audio", "Audio", "Аудіо", "Аудио"),
        ("network", "Network", "Мережа", "Сеть"),
        ("storage", "Storage", "Сховище", "Хранилище"),
        ("input", "Input", "Ввід", "Ввод"),
        ("other", "Other", "Інші", "Другие"),
    ] {
        let count = text_filtered
            .iter()
            .filter(|dev| device_class_key(&dev.class) == key)
            .count() as i32;
        chips.push(SourceChipData {
            key: key.into(),
            label: t(lang, en, uk, ru).into(),
            count,
            active: class_filter == key,
        });
    }
    ui.set_driver_class_chips(ModelRc::new(VecModel::from(chips)));

    // Detail panel for the selected device. When nothing is selected, show
    // the first visible device so the panel is never empty.
    let visible_indices: Vec<usize> = if st.driver_tab == 1 {
        st.driver_devices
            .iter()
            .enumerate()
            .filter(|(_, dev)| dev.is_problem)
            .map(|(index, _)| index)
            .collect()
    } else if st.driver_tab == 2 {
        filtered_indices
    } else {
        Vec::new()
    };
    let selected_index = st
        .driver_selected_device
        .filter(|index| visible_indices.contains(index))
        .or_else(|| visible_indices.first().copied());
    if let Some(index) = selected_index {
        let dev = &st.driver_devices[index];
        let data = device_data(dev, index, lang);
        ui.set_driver_has_selection(true);
        ui.set_driver_detail_name(data.name);
        ui.set_driver_detail_class(data.class_label);
        ui.set_driver_detail_class_tone(data.class_tone);
        ui.set_driver_detail_manufacturer(data.manufacturer);
        ui.set_driver_detail_status(data.status_label);
        ui.set_driver_detail_problem(dev.is_problem);
        ui.set_driver_detail_version(data.driver_version);
        ui.set_driver_detail_has_version(data.has_driver_version);
        ui.set_driver_detail_ids(data.all_ids);
        ui.set_driver_detail_hardware_id(data.hardware_id);
        ui.set_driver_detail_has_id(data.has_id);
    } else {
        ui.set_driver_has_selection(false);
        ui.set_driver_detail_name("".into());
        ui.set_driver_detail_class("".into());
        ui.set_driver_detail_class_tone(5);
        ui.set_driver_detail_manufacturer("".into());
        ui.set_driver_detail_status("".into());
        ui.set_driver_detail_problem(false);
        ui.set_driver_detail_version("".into());
        ui.set_driver_detail_has_version(false);
        ui.set_driver_detail_ids("".into());
        ui.set_driver_detail_hardware_id("".into());
        ui.set_driver_detail_has_id(false);
    }

    ui.set_driver_searching(st.driver_searching);
    ui.set_driver_error(driver_error_text(lang, st).into());
    ui.set_driver_searched_id(st.driver_searched_id.clone().into());
    let drivers: Vec<DriverData> = st
        .driver_results
        .iter()
        .enumerate()
        .map(|(index, driver)| driver_data(index, driver, lang, &st.platform))
        .collect();
    ui.set_driver_results_label(driver_results_label(st.driver_results.len(), lang).into());
    ui.set_driver_results(ModelRc::new(VecModel::from(drivers)));
    let examples: Vec<slint::SharedString> = st.driver_examples.iter().cloned().map(Into::into).collect();
    ui.set_driver_examples(ModelRc::new(VecModel::from(examples)));
}

fn stage_label(stage: &str, lang: i32) -> &'static str {
    match (stage, lang) {
        ("resolving", 1) => "Перевіряю актуальну версію пакета…",
        ("resolving", 2) => "Проверяю актуальную версию пакета…",
        ("resolving", _) => "Checking the current package version…",
        ("downloading", 1) => "Завантажую пакет…",
        ("downloading", 2) => "Загружаю пакет…",
        ("downloading", _) => "Downloading the package…",
        ("installing", 1) => "Встановлюю від імені root…",
        ("installing", 2) => "Устанавливаю от имени root…",
        ("installing", _) => "Installing as root…",
        ("terminal", 1) => "Відкриваю термінал для встановлення…",
        ("terminal", 2) => "Открываю терминал для установки…",
        ("terminal", _) => "Opening a terminal to install…",
        (_, 1) => "Виконую…",
        (_, 2) => "Выполняю…",
        _ => "Working…",
    }
}

fn apply_install_dialog(ui: &AppWindow, st: &AppState) {
    let lang = st.lang;
    ui.set_driver_install_phase(st.install_phase);
    if let Some(plan) = &st.install_plan {
        ui.set_driver_install_title(plan.title.clone().into());
        let version = if plan.version.trim().is_empty() {
            t(lang, "Not specified", "Не вказано", "Не указано").to_string()
        } else {
            plan.version.clone()
        };
        ui.set_driver_install_version(version.into());
        ui.set_driver_install_source(plan.source.clone().into());
        ui.set_driver_install_command(plan.command.clone().into());
        let note = if plan.downloaded {
            t(
                lang,
                "The file is already downloaded. Exactly it will be installed.",
                "Файл уже завантажено. Встановлюється саме він.",
                "Файл уже загружен. Устанавливается именно он.",
            )
        } else {
            t(
                lang,
                "The package will be downloaded first, then installed. The command in the log will show the actual path.",
                "Спершу пакет буде завантажено, потім встановлено. Команда в журналі покаже фактичний шлях.",
                "Сначала пакет будет загружен, затем установлен. Команда в журнале покажет фактический путь.",
            )
        };
        ui.set_driver_install_note(note.into());
    } else {
        ui.set_driver_install_title("".into());
        ui.set_driver_install_version("".into());
        ui.set_driver_install_source("".into());
        ui.set_driver_install_command("".into());
        ui.set_driver_install_note("".into());
    }
    ui.set_driver_install_stage(stage_label(&st.install_stage, lang).into());
    ui.set_driver_install_log(st.install_log.join("\n").into());
    ui.set_driver_install_outcome_status(st.install_status.clone().into());
    ui.set_driver_install_message(st.install_message.clone().into());
}

fn source_level(source: &str) -> i32 {
    match source {
        "pacman" | "Zypper" => 0,
        "AUR" => 1,
        "DNF" | "Flatpak" | "Winget" | "Windows Registry" => 2,
        "Snap" => 3,
        "APT" => 4,
        _ => 5,
    }
}

fn updates_found_label(count: usize, lang: i32) -> String {
    match lang {
        1 => format!("Доступно оновлень: {count}"),
        2 => format!("Доступно обновлений: {count}"),
        _ if count == 1 => "1 update available".to_string(),
        _ => format!("{count} updates available"),
    }
}

fn update_data(update: &SoftwareUpdate) -> UpdateData {
    let command = update.update_command.clone().unwrap_or_default();
    UpdateData {
        name: update.name.clone().into(),
        id: update.id.clone().into(),
        current_version: update.current_version.clone().into(),
        available_version: update.available_version.clone().into(),
        source: update.source.clone().into(),
        source_level: source_level(&update.source),
        needs_root: lumen_core::updates::command_needs_root(&command),
        has_command: !command.trim().is_empty(),
        command: command.into(),
    }
}

/// Push the in-app update-run dialog state (ADR-016). The administrator
/// password is never part of `AppState`; only whether one is needed is shown.
fn apply_updates_install_dialog(ui: &AppWindow, st: &AppState) {
    let lang = st.lang;
    let total = st.updates_install_total;
    let progress = if total == 0 {
        0.0
    } else if st.updates_install_finished {
        if st.updates_install_success {
            1.0
        } else {
            st.updates_install_done as f32 / total as f32
        }
    } else if st.updates_install_running {
        (st.updates_install_done as f32 + 0.5) / total as f32
    } else {
        0.0
    };
    let title = match lang {
        1 => format!("Оновлення ({total})"),
        2 => format!("Обновление ({total})"),
        _ => format!("Updating ({total})"),
    };
    ui.set_updates_install_open(st.updates_install_open);
    ui.set_updates_install_running(st.updates_install_running);
    ui.set_updates_install_done(st.updates_install_done as i32);
    ui.set_updates_install_total(total as i32);
    ui.set_updates_install_progress(progress.clamp(0.0, 1.0));
    ui.set_updates_install_progress_label(
        format!("{} / {}", st.updates_install_done, total).into(),
    );
    ui.set_updates_install_title(title.into());
    ui.set_updates_install_current(st.updates_install_current.clone().into());
    ui.set_updates_install_log(st.updates_install_log.join("\n").into());
    ui.set_updates_install_error(st.updates_install_error.clone().into());
    ui.set_updates_install_finished(st.updates_install_finished);
    ui.set_updates_install_success(st.updates_install_success);
    ui.set_updates_install_needs_password(
        st.updates_pending
            .iter()
            .any(|(_, command)| lumen_core::updates::command_needs_root(command)),
    );
}

fn open_updates_install(ui: &AppWindow, state: &SharedState, pending: Vec<(String, String)>) {
    if pending.is_empty() {
        return;
    }
    let mut st = state.lock().unwrap();
    if st.updates_install_running {
        return;
    }
    st.updates_pending = pending;
    st.updates_install_open = true;
    st.updates_install_running = false;
    st.updates_install_done = 0;
    st.updates_install_total = st.updates_pending.len();
    st.updates_install_current = st
        .updates_pending
        .first()
        .map(|(name, _)| name.clone())
        .unwrap_or_default();
    st.updates_install_log.clear();
    st.updates_install_error.clear();
    st.updates_install_finished = false;
    st.updates_install_success = false;
    apply_updates_install_dialog(ui, &st);
}

fn confirm_updates_install(ui: &AppWindow, state: &SharedState, password: String) {
    let (pending, rt, lang) = {
        let mut st = state.lock().unwrap();
        if st.updates_install_running || st.updates_pending.is_empty() {
            return;
        }
        let needs_root = st
            .updates_pending
            .iter()
            .any(|(_, command)| lumen_core::updates::command_needs_root(command));
        if needs_root && password.is_empty() {
            st.updates_install_error = t(
                st.lang,
                "Enter the administrator password to continue.",
                "Введіть пароль адміністратора, щоб продовжити.",
                "Введите пароль администратора, чтобы продолжить.",
            )
            .to_string();
            apply_updates_install_dialog(ui, &st);
            return;
        }
        st.updates_install_running = true;
        st.updates_install_error.clear();
        st.updates_install_finished = false;
        st.updates_install_success = false;
        st.updates_install_done = 0;
        st.updates_install_total = st.updates_pending.len();
        st.updates_install_log.clear();
        st.updates_install_current = st
            .updates_pending
            .first()
            .map(|(name, _)| name.clone())
            .unwrap_or_default();
        apply_updates_install_dialog(ui, &st);
        (st.updates_pending.clone(), st.rt.clone(), st.lang)
    };
    let ui_weak = ui.as_weak();
    let shared = state.clone();
    rt.spawn(async move {
        let mut failure: Option<String> = None;
        for (index, (name, command)) in pending.iter().enumerate() {
            {
                let ui2 = ui_weak.clone();
                let state2 = shared.clone();
                let name = name.clone();
                let command = command.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui2.upgrade() else { return };
                    let mut st = state2.lock().unwrap();
                    st.updates_install_current = name;
                    st.updates_install_log.push(format!("$ {command}"));
                    apply_updates_install_dialog(&ui, &st);
                });
            }
            let needs_root = lumen_core::updates::command_needs_root(command);
            let result = lumen_core::updates::run_update_command(
                command,
                if needs_root { Some(password.as_str()) } else { None },
                &mut |line| {
                    let ui2 = ui_weak.clone();
                    let state2 = shared.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(ui) = ui2.upgrade() else { return };
                        let mut st = state2.lock().unwrap();
                        st.updates_install_log.push(line);
                        if st.updates_install_log.len() > 600 {
                            let overflow = st.updates_install_log.len() - 600;
                            st.updates_install_log.drain(0..overflow);
                        }
                        apply_updates_install_dialog(&ui, &st);
                    });
                },
            )
            .await;
            match result {
                Ok(()) => {
                    let ui2 = ui_weak.clone();
                    let state2 = shared.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(ui) = ui2.upgrade() else { return };
                        let mut st = state2.lock().unwrap();
                        st.updates_install_done = index + 1;
                        apply_updates_install_dialog(&ui, &st);
                    });
                }
                Err(error) => {
                    failure = Some(format!("{name}: {error}"));
                    break;
                }
            }
        }
        // `password` is dropped here with the task and was never stored.
        drop(password);
        {
            let ui2 = ui_weak.clone();
            let state2 = shared.clone();
            let failure = failure.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = ui2.upgrade() else { return };
                let mut st = state2.lock().unwrap();
                st.updates_install_running = false;
                st.updates_install_finished = true;
                st.updates_install_success = failure.is_none();
                if let Some(error) = failure {
                    st.updates_install_log.push(format!("✗ {error}"));
                    st.updates_install_error = error;
                } else {
                    let message = match lang {
                        1 => "Усі оновлення встановлено.".to_string(),
                        2 => "Все обновления установлены.".to_string(),
                        _ => "All updates were installed.".to_string(),
                    };
                    st.updates_install_log.push(format!("✓ {message}"));
                }
                apply_updates_install_dialog(&ui, &st);
            });
        }
        refresh_updates(ui_weak, shared);
    });
}

fn update_matches(update: &SoftwareUpdate, needle: &str) -> bool {
    needle.is_empty()
        || update.name.to_lowercase().contains(needle)
        || update.id.to_lowercase().contains(needle)
        || update.source.to_lowercase().contains(needle)
}

fn apply_updates_view(ui: &AppWindow, st: &AppState) {
    let lang = st.lang;
    ui.set_updates_loading(st.updates_loading);
    ui.set_updates_loaded(st.updates.is_some());
    ui.set_updates_error(st.updates_error.clone().into());
    let Some(result) = &st.updates else {
        ui.set_updates_installed_count("".into());
        ui.set_updates_available_count("".into());
        ui.set_updates_sources_label("".into());
        ui.set_updates_warnings("".into());
        ui.set_updates_found_label("".into());
        ui.set_updates_has_any(false);
        ui.set_updates_has_visible(false);
        ui.set_updates(ModelRc::new(VecModel::from(Vec::<UpdateData>::new())));
        return;
    };
    let needle = st.updates_filter.trim().to_lowercase();
    let visible: Vec<UpdateData> = result
        .updates
        .iter()
        .filter(|update| update_matches(update, &needle))
        .map(update_data)
        .collect();
    ui.set_updates_installed_count(result.installed_count.to_string().into());
    ui.set_updates_available_count(result.updates.len().to_string().into());
    let sources = if result.sources_checked.is_empty() {
        "—".to_string()
    } else {
        result.sources_checked.join(" · ")
    };
    ui.set_updates_sources_label(sources.into());
    ui.set_updates_warnings(result.warnings.join(" · ").into());
    ui.set_updates_found_label(updates_found_label(result.updates.len(), lang).into());
    ui.set_updates_has_any(!result.updates.is_empty());
    ui.set_updates_has_visible(!visible.is_empty());
    ui.set_updates(ModelRc::new(VecModel::from(visible)));
}

fn app_key(app: &InstalledApp) -> String {
    if app.id.trim().is_empty() {
        app.name.clone()
    } else {
        app.id.clone()
    }
}

fn inventory_filtered<'a>(result: &'a InventoryResult, st: &AppState) -> Vec<&'a InstalledApp> {
    let needle = st.inventory_filter.trim().to_lowercase();
    let mut apps: Vec<&InstalledApp> = result
        .apps
        .iter()
        .filter(|app| {
            if st.inventory_source != "all" && app.source != st.inventory_source {
                return false;
            }
            if needle.is_empty() {
                return true;
            }
            [
                app.name.as_str(),
                app.id.as_str(),
                app.version.as_str(),
                app.source.as_str(),
                app.publisher.as_deref().unwrap_or(""),
                app.install_location.as_deref().unwrap_or(""),
            ]
            .iter()
            .any(|value| value.to_lowercase().contains(&needle))
        })
        .collect();
    match st.inventory_sort {
        1 => apps.sort_by(|a, b| {
            b.name
                .to_lowercase()
                .cmp(&a.name.to_lowercase())
                .then_with(|| app_key(a).cmp(&app_key(b)))
        }),
        2 => apps.sort_by(|a, b| {
            a.source
                .to_lowercase()
                .cmp(&b.source.to_lowercase())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
        3 => apps.sort_by(|a, b| {
            b.version
                .cmp(&a.version)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
        _ => apps.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| app_key(a).cmp(&app_key(b)))
        }),
    }
    apps
}

fn installed_detail(app: &InstalledApp) -> String {
    let mut parts = Vec::new();
    if !app.id.is_empty() && app.id != app.name {
        parts.push(app.id.clone());
    }
    if let Some(publisher) = app.publisher.as_deref().filter(|p| !p.trim().is_empty()) {
        parts.push(publisher.to_string());
    }
    if let Some(location) = app.install_location.as_deref().filter(|l| !l.trim().is_empty()) {
        parts.push(location.to_string());
    }
    parts.join(" · ")
}

fn installed_data(app: &InstalledApp, selected_key: Option<&str>) -> InstalledData {
    let location = app.install_location.clone().unwrap_or_default();
    InstalledData {
        name: app.name.clone().into(),
        id: app.id.clone().into(),
        version: app.version.clone().into(),
        source: app.source.clone().into(),
        source_level: source_level(&app.source),
        detail: installed_detail(app).into(),
        publisher: app.publisher.clone().unwrap_or_default().into(),
        location: location.clone().into(),
        has_location: !location.trim().is_empty(),
        is_selected: selected_key == Some(app_key(app).as_str()),
    }
}

fn apply_inventory_view(ui: &AppWindow, st: &AppState) {
    let lang = st.lang;
    ui.set_installed_loading(st.inventory_loading);
    ui.set_installed_loaded(st.inventory.is_some());
    ui.set_installed_error(st.inventory_error.clone().into());
    let Some(result) = &st.inventory else {
        ui.set_installed_total_count("".into());
        ui.set_installed_sources_label("".into());
        ui.set_installed_warnings("".into());
        ui.set_installed_count_label("".into());
        ui.set_installed_has_any(false);
        ui.set_installed_has_visible(false);
        ui.set_installed_has_more(false);
        ui.set_installed_apps(ModelRc::new(VecModel::from(Vec::<InstalledData>::new())));
        ui.set_installed_chips(ModelRc::new(VecModel::from(Vec::<SourceChipData>::new())));
        ui.set_installed_sort(st.inventory_sort);
        ui.set_installed_has_selection(false);
        return;
    };
    let filtered = inventory_filtered(result, st);
    let visible_count = st.inventory_visible.min(filtered.len());
    // Keep the selected app in the detail panel; default to the first visible.
    let selected_key = st
        .inventory_selected
        .as_deref()
        .filter(|key| filtered.iter().any(|app| app_key(app) == *key))
        .map(str::to_string)
        .or_else(|| filtered.first().map(|app| app_key(app)));
    let apps: Vec<InstalledData> = filtered[..visible_count]
        .iter()
        .map(|app| installed_data(app, selected_key.as_deref()))
        .collect();
    let selected_app = selected_key
        .as_deref()
        .and_then(|key| filtered.iter().find(|app| app_key(app) == key).copied());
    ui.set_installed_sort(st.inventory_sort);
    if let Some(app) = selected_app {
        ui.set_installed_detail(installed_data(app, Some(app_key(app).as_str())));
        ui.set_installed_has_selection(true);
    } else {
        ui.set_installed_has_selection(false);
    }
    let mut counts: std::collections::BTreeMap<String, i32> = std::collections::BTreeMap::new();
    for app in &result.apps {
        *counts.entry(app.source.clone()).or_insert(0) += 1;
    }
    let mut chips = vec![SourceChipData {
        key: "all".into(),
        label: t(lang, "All", "Усі", "Все").into(),
        count: result.apps.len() as i32,
        active: st.inventory_source == "all",
    }];
    for (source, count) in counts {
        chips.push(SourceChipData {
            key: source.clone().into(),
            label: source.clone().into(),
            count,
            active: st.inventory_source == source,
        });
    }
    ui.set_installed_total_count(result.apps.len().to_string().into());
    let sources = if result.sources_checked.is_empty() {
        "—".to_string()
    } else {
        result.sources_checked.join(" · ")
    };
    ui.set_installed_sources_label(sources.into());
    ui.set_installed_warnings(result.warnings.join(" · ").into());
    let count_label = match lang {
        1 => format!("Показано {} із {}", apps.len(), filtered.len()),
        2 => format!("Показано {} из {}", apps.len(), filtered.len()),
        _ => format!("Showing {} of {}", apps.len(), filtered.len()),
    };
    ui.set_installed_count_label(count_label.into());
    ui.set_installed_has_any(!result.apps.is_empty());
    ui.set_installed_has_visible(!filtered.is_empty());
    ui.set_installed_has_more(filtered.len() > visible_count);
    ui.set_installed_apps(ModelRc::new(VecModel::from(apps)));
    ui.set_installed_chips(ModelRc::new(VecModel::from(chips)));
}

fn category_label(category: &str, lang: i32) -> String {
    match category {
        "app" => t(lang, "Apps", "Програми", "Программы").to_string(),
        "game" => t(lang, "Games", "Ігри", "Игры").to_string(),
        "document" => t(lang, "Documents", "Документи", "Документы").to_string(),
        "video" | "audio" | "image" | "media" => t(lang, "Media", "Медіа", "Медиа").to_string(),
        "archive" | "other" => t(lang, "Archives", "Архіви", "Архивы").to_string(),
        other => other.to_string(),
    }
}

fn history_detail(entry: &SearchHistoryEntry, lang: i32) -> String {
    let mut parts = Vec::new();
    if let Some(category) = entry.category.as_deref().filter(|c| !c.trim().is_empty()) {
        parts.push(category_label(category, lang));
    }
    let count = entry.result_count.max(0);
    let results = match lang {
        1 if count == 1 => "1 результат".to_string(),
        1 => format!("{count} результатів"),
        2 if count == 1 => "1 результат".to_string(),
        2 => format!("{count} результатов"),
        _ if count == 1 => "1 result".to_string(),
        _ => format!("{count} results"),
    };
    parts.push(results);
    parts.push(entry.created_at.format("%Y-%m-%d %H:%M").to_string());
    parts.join(" · ")
}

fn apply_history_view(ui: &AppWindow, st: &AppState) {
    let entries: Vec<HistoryData> = st
        .history
        .iter()
        .map(|entry| HistoryData {
            query: entry.query.clone().into(),
            detail: history_detail(entry, st.lang).into(),
        })
        .collect();
    ui.set_history_loading(st.history_loading);
    ui.set_history_loaded(st.history_loaded);
    ui.set_history_has_entries(!entries.is_empty());
    ui.set_history_entries(ModelRc::new(VecModel::from(entries)));
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex_value(bytes[index + 1]), hex_value(bytes[index + 2])) {
                out.push((high << 4) | low);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn driver_file_name(driver: &DriverDetail, platform: &PlatformInfo) -> String {
    let url = driver.download_urls.first().map(String::as_str).unwrap_or("");
    let raw = url.rsplit('/').next().unwrap_or("").split('?').next().unwrap_or("");
    let base = percent_decode(raw);
    if base.contains('.') && !base.is_empty() {
        return base;
    }
    if platform.platform == Platform::Windows {
        format!("{}.cab", driver.title)
    } else if driver.title.trim().is_empty() {
        "driver-package".to_string()
    } else {
        driver.title.clone()
    }
}

fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    #[cfg(target_os = "linux")]
    let candidates: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];
    #[cfg(target_os = "windows")]
    let candidates: &[(&str, &[&str])] = &[("cmd", &["/C", "clip"])];
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let candidates: &[(&str, &[&str])] = &[];
    for (program, args) in candidates {
        let child = Command::new(program)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else { continue };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        if child.wait().map(|status| status.success()).unwrap_or(false) {
            return Ok(());
        }
    }
    Err("no clipboard tool was found (install wl-clipboard, xclip or xsel)".to_string())
}

fn refresh_driver_devices(ui_weak: slint::Weak<AppWindow>, state: SharedState) {
    let rt = {
        let mut st = state.lock().unwrap();
        if st.driver_devices_loading {
            return;
        }
        st.driver_devices_loading = true;
        if let Some(ui) = ui_weak.upgrade() {
            apply_drivers_view(&ui, &st);
        }
        st.rt.clone()
    };
    rt.spawn(async move {
        let devices = tokio::task::spawn_blocking(lumen_core::device::enumerate)
            .await
            .unwrap_or_default();
        let _ = slint::invoke_from_event_loop(move || {
            let mut st = state.lock().unwrap();
            st.driver_devices = devices;
            st.driver_devices_loaded = true;
            st.driver_devices_loading = false;
            if let Some(ui) = ui_weak.upgrade() {
                apply_drivers_view(&ui, &st);
            }
        });
    });
}

fn start_driver_search(ui_weak: slint::Weak<AppWindow>, state: SharedState, query: String) {
    let target = query.trim().to_string();
    if target.is_empty() {
        return;
    }
    let (generation, rt) = {
        let mut st = state.lock().unwrap();
        st.driver_seq += 1;
        st.driver_query = target.clone();
        st.driver_searched_id = target.clone();
        st.driver_searching = true;
        st.driver_error_raw = None;
        st.driver_not_found = false;
        st.driver_results.clear();
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_driver_query(target.clone().into());
            apply_drivers_view(&ui, &st);
        }
        (st.driver_seq, st.rt.clone())
    };
    rt.spawn(async move {
        let result = lumen_core::search_drivers(target).await;
        let _ = slint::invoke_from_event_loop(move || {
            let mut st = state.lock().unwrap();
            if st.driver_seq != generation {
                return;
            }
            st.driver_searching = false;
            match result {
                Ok(drivers) => {
                    if drivers.is_empty() {
                        st.driver_not_found = true;
                    } else {
                        st.driver_results = drivers;
                    }
                }
                Err(error) => {
                    st.driver_error_raw = Some(error);
                }
            }
            if let Some(ui) = ui_weak.upgrade() {
                apply_drivers_view(&ui, &st);
            }
        });
    });
}

fn refresh_updates(ui_weak: slint::Weak<AppWindow>, state: SharedState) {
    let rt = {
        let mut st = state.lock().unwrap();
        if st.updates_loading {
            return;
        }
        st.updates_loading = true;
        st.updates_error.clear();
        if let Some(ui) = ui_weak.upgrade() {
            apply_updates_view(&ui, &st);
        }
        st.rt.clone()
    };
    rt.spawn(async move {
        let result = lumen_core::updates::check_software_updates().await;
        let _ = slint::invoke_from_event_loop(move || {
            let mut st = state.lock().unwrap();
            st.updates_loading = false;
            st.updates = Some(result);
            if let Some(ui) = ui_weak.upgrade() {
                apply_updates_view(&ui, &st);
            }
        });
    });
}

fn refresh_inventory(ui_weak: slint::Weak<AppWindow>, state: SharedState) {
    let rt = {
        let mut st = state.lock().unwrap();
        if st.inventory_loading {
            return;
        }
        st.inventory_loading = true;
        st.inventory_error.clear();
        if let Some(ui) = ui_weak.upgrade() {
            apply_inventory_view(&ui, &st);
        }
        st.rt.clone()
    };
    rt.spawn(async move {
        let result = lumen_core::inventory::get_software_inventory().await;
        let _ = slint::invoke_from_event_loop(move || {
            let mut st = state.lock().unwrap();
            st.inventory_loading = false;
            st.inventory_source = "all".to_string();
            st.inventory_visible = 250;
            st.inventory = Some(result);
            if let Some(ui) = ui_weak.upgrade() {
                apply_inventory_view(&ui, &st);
            }
        });
    });
}

fn refresh_history(ui_weak: slint::Weak<AppWindow>, state: SharedState) {
    let (core, rt) = {
        let mut st = state.lock().unwrap();
        if st.history_loading {
            return;
        }
        st.history_loading = true;
        if let Some(ui) = ui_weak.upgrade() {
            apply_history_view(&ui, &st);
        }
        (st.core.clone(), st.rt.clone())
    };
    rt.spawn(async move {
        let entries = core.db.get_search_history(100).await.unwrap_or_default();
        let _ = slint::invoke_from_event_loop(move || {
            let mut st = state.lock().unwrap();
            st.history_loading = false;
            st.history_loaded = true;
            st.history = entries;
            if let Some(ui) = ui_weak.upgrade() {
                apply_history_view(&ui, &st);
            }
        });
    });
}

fn clear_history(ui_weak: slint::Weak<AppWindow>, state: SharedState) {
    let (core, rt, lang) = {
        let st = state.lock().unwrap();
        (st.core.clone(), st.rt.clone(), st.lang)
    };
    rt.spawn(async move {
        let result = core.db.clear_search_history().await;
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let toast = {
                let mut st = state.lock().unwrap();
                match &result {
                    Ok(()) => {
                        st.history.clear();
                        st.history_loaded = true;
                        Some(match lang {
                            1 => "Історію очищено".to_string(),
                            2 => "История очищена".to_string(),
                            _ => "History cleared".to_string(),
                        })
                    }
                    Err(error) => Some(format!(
                        "{}: {error}",
                        t(lang, "Could not clear history", "Не вдалося очистити історію", "Не удалось очистить историю")
                    )),
                }
            };
            {
                let st = state.lock().unwrap();
                apply_history_view(&ui, &st);
            }
            if let Some(message) = toast {
                show_toast_weak(&ui.as_weak(), &state, message);
            }
        });
    });
}

fn handle_driver_download(ui: &AppWindow, state: &SharedState, index: i32) {
    let (driver, platform, core, rt, save_dir, searched_id) = {
        let st = state.lock().unwrap();
        let Some(driver) = st.driver_results.get(index.max(0) as usize).cloned() else {
            return;
        };
        (
            driver,
            st.platform.clone(),
            st.core.clone(),
            st.rt.clone(),
            st.download_dir.clone(),
            st.driver_searched_id.clone(),
        )
    };
    let Some(url) = driver.download_urls.first().cloned() else { return };
    let file_name = driver_file_name(&driver, &platform);
    let hardware_id = if platform.platform == Platform::Linux && platform.available {
        Some(if driver.hardware_id.trim().is_empty() {
            searched_id
        } else {
            driver.hardware_id.clone()
        })
    } else {
        None
    };
    let ui_weak = ui.as_weak();
    let shared = state.clone();
    rt.spawn(async move {
        let outcome = lumen_core::downloader::start_download(
            &core.downloads,
            url,
            file_name.clone(),
            Some(save_dir),
            None,
            hardware_id,
        )
        .await;
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            match outcome {
                Ok(task) => {
                    {
                        let mut st = shared.lock().unwrap();
                        if !st.downloads.iter().any(|t| t.id == task.id) {
                            st.downloads.insert(0, task);
                        }
                        refresh_downloads(&ui, &st);
                    }
                    let lang = shared.lock().unwrap().lang;
                    let message = match lang {
                        1 => format!("Завантаження: {file_name}"),
                        2 => format!("Загрузка: {file_name}"),
                        _ => format!("Downloading {file_name}"),
                    };
                    show_toast_weak(&ui.as_weak(), &shared, message);
                }
                Err(error) => show_toast_weak(&ui.as_weak(), &shared, error),
            }
        });
    });
}

fn request_driver_install(ui: &AppWindow, state: &SharedState, index: i32) {
    let (hardware_id, core, rt) = {
        let mut st = state.lock().unwrap();
        let Some(driver) = st.driver_results.get(index.max(0) as usize).cloned() else {
            return;
        };
        if st.install_phase == 1 || st.install_phase == 4 {
            return;
        }
        let hardware_id = if !driver.hardware_id.trim().is_empty() {
            driver.hardware_id.clone()
        } else {
            st.driver_searched_id.clone()
        };
        if hardware_id.trim().is_empty() {
            return;
        }
        st.install_phase = 4;
        st.install_plan = None;
        st.install_hardware_id = hardware_id.clone();
        st.install_stage.clear();
        st.install_log.clear();
        st.install_status.clear();
        st.install_message.clear();
        apply_install_dialog(ui, &st);
        ui.set_driver_install_rendered(true);
        ui.set_driver_install_open(true);
        (hardware_id, st.core.clone(), st.rt.clone())
    };
    let ui_weak = ui.as_weak();
    let shared = state.clone();
    rt.spawn(async move {
        let result = lumen_core::installer::prepare(&core.downloads, &hardware_id).await;
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = shared.lock().unwrap();
            match result {
                Ok(plan) => {
                    st.install_plan = Some(plan);
                    st.install_phase = 0;
                }
                Err(error) => {
                    st.install_phase = 3;
                    st.install_status = "failed".to_string();
                    st.install_message = error;
                }
            }
            apply_install_dialog(&ui, &st);
        });
    });
}

fn confirm_driver_install(ui: &AppWindow, state: &SharedState) {
    let (plan, core, rt) = {
        let mut st = state.lock().unwrap();
        if st.install_phase != 0 {
            return;
        }
        let Some(plan) = st.install_plan.clone() else { return };
        st.install_phase = 1;
        st.install_stage.clear();
        st.install_log.clear();
        st.install_status.clear();
        st.install_message.clear();
        apply_install_dialog(ui, &st);
        (plan, st.core.clone(), st.rt.clone())
    };
    let ui_weak = ui.as_weak();
    let shared = state.clone();
    rt.spawn(async move {
        let result = lumen_core::installer::install(&core.downloads, &plan.hardware_id, &plan.url).await;
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let (lang, installed) = {
                let mut st = shared.lock().unwrap();
                let lang = st.lang;
                match result {
                    Ok(outcome) => {
                        st.install_phase = 2;
                        st.install_status = outcome.status.clone();
                        st.install_message = outcome.message.clone();
                    }
                    Err(error) => {
                        st.install_phase = 3;
                        st.install_status = "failed".to_string();
                        st.install_message = error;
                    }
                }
                let installed = st.install_phase == 2 && st.install_status == "installed";
                apply_install_dialog(&ui, &st);
                (lang, installed)
            };
            if installed {
                let message = match lang {
                    1 => "Драйвер встановлено. Перезавантажте систему.",
                    2 => "Драйвер установлен. Перезагрузите систему.",
                    _ => "Driver installed. Reboot the system.",
                };
                show_toast_weak(&ui.as_weak(), &shared, message.to_string());
            }
        });
    });
}

fn handle_view_changed(ui: &AppWindow, state: &SharedState, view: i32) {
    let ui_weak = ui.as_weak();
    match view {
        2 => {
            let needs_devices = {
                let st = state.lock().unwrap();
                apply_drivers_view(ui, &st);
                !st.driver_devices_loaded && !st.driver_devices_loading
            };
            if needs_devices {
                refresh_driver_devices(ui_weak, state.clone());
            }
        }
        3 => {
            let needs_updates = {
                let st = state.lock().unwrap();
                apply_updates_view(ui, &st);
                st.updates.is_none() && !st.updates_loading
            };
            if needs_updates {
                refresh_updates(ui_weak, state.clone());
            }
        }
        4 => {
            let needs_inventory = {
                let st = state.lock().unwrap();
                apply_inventory_view(ui, &st);
                st.inventory.is_none() && !st.inventory_loading
            };
            if needs_inventory {
                refresh_inventory(ui_weak, state.clone());
            }
        }
        5 => {
            refresh_history(ui_weak, state.clone());
        }
        6 => {
            let st = state.lock().unwrap();
            apply_settings_view(ui, &st);
            apply_update_dialog(ui, &st);
        }
        _ => {}
    }
}


// ── Stage 6: settings and auto-update ─────────────────────────────────────

fn tools_status_label(lang: i32) -> String {
    let installed = t(lang, "installed", "встановлено", "установлено");
    let missing = t(lang, "not installed", "не встановлено", "не установлено");
    let ytdlp = if lumen_core::ytdlp::find_binary().is_some() {
        installed
    } else {
        missing
    };
    let gallery = if lumen_core::gallerydl::find_binary().is_some() {
        installed
    } else {
        missing
    };
    format!("yt-dlp: {ytdlp} · gallery-dl: {gallery}")
}

/// Push explicit tool paths and the optional SearXNG URL into the core
/// modules before a search or download starts.
fn apply_tool_settings(settings: &AppSettings) {
    let optional_path = |value: &str| {
        let value = value.trim();
        (!value.is_empty()).then(|| PathBuf::from(value))
    };
    lumen_core::ytdlp::set_configured_path(optional_path(&settings.ytdlp_path));
    lumen_core::gallerydl::set_configured_path(optional_path(&settings.gallerydl_path));
    let searx = settings.searxng_url.trim();
    lumen_core::search::web::set_searxng_url(
        (!searx.is_empty()).then(|| settings.searxng_url.clone()),
    );
}

fn apply_settings_view(ui: &AppWindow, st: &AppState) {
    ui.set_settings_download_dir(st.settings_draft_dir.clone().into());
    ui.set_settings_default_dir(lumen_core::downloader::default_download_dir().into());
    ui.set_settings_concurrency(st.settings.concurrent_downloads as i32);
    ui.set_settings_auto_open(st.settings.auto_open_downloads);
    ui.set_settings_ytdlp_path(st.settings.ytdlp_path.clone().into());
    ui.set_settings_gallerydl_path(st.settings.gallerydl_path.clone().into());
    ui.set_settings_searxng_url(st.settings.searxng_url.clone().into());
    ui.set_settings_tools_status(tools_status_label(st.lang).into());
    ui.set_update_checking(st.update_checking);
}

fn update_status_text(status: &str, lang: i32) -> &'static str {
    match (status, lang) {
        ("downloading", 1) => "Завантаження оновлення…",
        ("downloading", 2) => "Загрузка обновления…",
        ("downloading", _) => "Downloading update…",
        ("installing", 1) => "Встановлення оновлення…",
        ("installing", 2) => "Установка обновления…",
        ("installing", _) => "Installing update…",
        ("restarting", 1) => "Перезапуск Lumen…",
        ("restarting", 2) => "Перезапуск Lumen…",
        ("restarting", _) => "Restarting Lumen…",
        (_, 1) => "Завантаження оновлення…",
        (_, 2) => "Загрузка обновления…",
        _ => "Downloading update…",
    }
}

fn apply_update_dialog(ui: &AppWindow, st: &AppState) {
    ui.set_update_open(st.update_dialog_open);
    ui.set_update_rendered(st.update_dialog_rendered);
    if let Some(info) = &st.update_info {
        ui.set_update_version(info.version.clone().into());
        ui.set_update_current_version(info.current_version.clone().into());
        ui.set_update_notes(info.notes.clone().unwrap_or_default().into());
    } else {
        ui.set_update_version("".into());
        ui.set_update_current_version(env!("CARGO_PKG_VERSION").into());
        ui.set_update_notes("".into());
    }
    ui.set_update_installing(st.update_installing);
    ui.set_update_progress(st.update_progress);
    ui.set_update_progress_label(st.update_progress_label.clone().into());
    ui.set_update_status_label(update_status_text(&st.update_status, st.lang).into());
    ui.set_update_error(st.update_error.clone().into());
}

fn format_update_progress(downloaded: u64, total: Option<u64>) -> (f32, String) {
    let downloaded_label = format_bytes(Some(downloaded));
    match total.filter(|total| *total > 0) {
        Some(total) => {
            let fraction = (downloaded as f64 / total as f64).clamp(0.0, 1.0) as f32;
            let label = format!(
                "{} / {} · {}%",
                downloaded_label,
                format_bytes(Some(total)),
                (fraction * 100.0).round() as i32
            );
            (fraction, label)
        }
        None => (0.0, downloaded_label),
    }
}

fn reproject_language(ui: &AppWindow, st: &mut AppState) {
    if !st.groups.is_empty() {
        refresh_tiles(ui, st);
    }
    if st.selected_group.is_some() {
        populate_sources(ui, st);
    }
    refresh_downloads(ui, st);
    apply_drivers_view(ui, st);
    apply_install_dialog(ui, st);
    apply_updates_view(ui, st);
    apply_inventory_view(ui, st);
    apply_history_view(ui, st);
    apply_settings_view(ui, st);
    apply_update_dialog(ui, st);
}

fn check_updates(ui_weak: slint::Weak<AppWindow>, state: SharedState, manual: bool) {
    let rt = {
        let mut st = state.lock().unwrap();
        if st.update_checking || st.update_installing {
            return;
        }
        st.update_checking = true;
        if let Some(ui) = ui_weak.upgrade() {
            apply_settings_view(&ui, &st);
        }
        st.rt.clone()
    };
    let shared = state.clone();
    rt.spawn(async move {
        let result = updater::check_lumen_update(env!("CARGO_PKG_VERSION")).await;
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut toast = None;
            {
                let mut st = shared.lock().unwrap();
                let lang = st.lang;
                st.update_checking = false;
                match result {
                    Ok(Some(info)) => {
                        st.update_info = Some(info);
                        st.update_installing = false;
                        st.update_progress = 0.0;
                        st.update_progress_label.clear();
                        st.update_status.clear();
                        st.update_error.clear();
                        st.update_dialog_rendered = true;
                        st.update_dialog_open = true;
                        apply_update_dialog(&ui, &st);
                    }
                    Ok(None) => {
                        if manual {
                            toast = Some(
                                match lang {
                                    1 => "Lumen оновлено до останньої версії",
                                    2 => "Lumen обновлён до последней версии",
                                    _ => "Lumen is up to date",
                                }
                                .to_string(),
                            );
                        }
                    }
                    Err(_error) => {
                        if manual {
                            toast = Some(
                                match lang {
                                    1 => "Не вдалося перевірити оновлення",
                                    2 => "Не удалось проверить обновления",
                                    _ => "Could not check for updates",
                                }
                                .to_string(),
                            );
                        }
                    }
                }
                apply_settings_view(&ui, &st);
            }
            if let Some(message) = toast {
                show_toast_weak(&ui.as_weak(), &shared, message);
            }
        });
    });
}

fn save_settings(
    ui: &AppWindow,
    state: &SharedState,
    dir: String,
    concurrency: i32,
    auto_open: bool,
    ytdlp_path: String,
    gallerydl_path: String,
    searxng_url: String,
) {
    let (core, rt, mut next) = {
        let st = state.lock().unwrap();
        let next = AppSettings {
            download_dir: dir.trim().to_string(),
            concurrent_downloads: concurrency.clamp(1, 8) as usize,
            theme: st.settings.theme.clone(),
            language: AppSettings::language_code(st.lang).to_string(),
            auto_open_downloads: auto_open,
            ytdlp_path: ytdlp_path.trim().to_string(),
            gallerydl_path: gallerydl_path.trim().to_string(),
            searxng_url: searxng_url.trim().to_string(),
        };
        (st.core.clone(), st.rt.clone(), next)
    };
    next.normalize();
    let ui_weak = ui.as_weak();
    let shared = state.clone();
    rt.spawn(async move {
        let outcome: Result<AppSettings, String> = match settings::save(&core.db, &next).await {
            Ok(saved) => {
                let dir_result = if saved.download_dir.is_empty() {
                    Ok(())
                } else {
                    lumen_core::downloader::set_download_dir(&core.db, saved.download_dir.clone()).await
                };
                match dir_result {
                    Ok(()) => {
                        core.downloads.set_concurrency(saved.concurrent_downloads).await;
                        Ok(saved)
                    }
                    Err(error) => Err(error),
                }
            }
            Err(error) => Err(error),
        };
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let message = {
                let mut st = shared.lock().unwrap();
                let lang = st.lang;
                match outcome {
                    Ok(saved) => {
                        st.settings = saved;
                        st.settings_draft_dir = st.settings.download_dir.clone();
                        st.download_dir = effective_download_dir(&st.settings);
                        apply_tool_settings(&st.settings);
                        ui.set_download_dir(st.download_dir.clone().into());
                        apply_settings_view(&ui, &st);
                        refresh_downloads(&ui, &st);
                        match lang {
                            1 => "Налаштування збережено".to_string(),
                            2 => "Настройки сохранены".to_string(),
                            _ => "Settings saved".to_string(),
                        }
                    }
                    Err(error) => format!(
                        "{}: {error}",
                        t(
                            lang,
                            "Failed to save settings",
                            "Не вдалося зберегти налаштування",
                            "Не удалось сохранить настройки"
                        )
                    ),
                }
            };
            show_toast_weak(&ui.as_weak(), &shared, message);
        });
    });
}

fn reset_settings(ui: &AppWindow, state: &SharedState) {
    let (core, rt) = {
        let st = state.lock().unwrap();
        (st.core.clone(), st.rt.clone())
    };
    let ui_weak = ui.as_weak();
    let shared = state.clone();
    rt.spawn(async move {
        let outcome = settings::reset(&core.db).await;
        if outcome.is_ok() {
            core.downloads
                .set_concurrency(AppSettings::default().concurrent_downloads)
                .await;
        }
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let message = {
                let mut st = shared.lock().unwrap();
                let lang = st.lang;
                match outcome {
                    Ok(defaults) => {
                        st.settings = defaults;
                        st.settings_draft_dir = st.settings.download_dir.clone();
                        st.download_dir = effective_download_dir(&st.settings);
                        apply_tool_settings(&st.settings);
                        ui.set_download_dir(st.download_dir.clone().into());
                        st.lang = st.settings.language_index();
                        ui.set_lang(st.lang);
                        reproject_language(&ui, &mut st);
                        apply_settings_view(&ui, &st);
                        match st.lang {
                            1 => "Налаштування скинуто".to_string(),
                            2 => "Настройки сброшены".to_string(),
                            _ => "Settings reset".to_string(),
                        }
                    }
                    Err(error) => format!(
                        "{}: {error}",
                        t(
                            lang,
                            "Failed to save settings",
                            "Не вдалося зберегти налаштування",
                            "Не удалось сохранить настройки"
                        )
                    ),
                }
            };
            show_toast_weak(&ui.as_weak(), &shared, message);
        });
    });
}

fn install_update(ui: &AppWindow, state: &SharedState) {
    let (info, rt) = {
        let mut st = state.lock().unwrap();
        if st.update_installing {
            return;
        }
        let Some(info) = st.update_info.clone() else { return };
        st.update_installing = true;
        st.update_progress = 0.0;
        st.update_progress_label.clear();
        st.update_status = "downloading".to_string();
        st.update_error.clear();
        apply_update_dialog(ui, &st);
        (info, st.rt.clone())
    };
    let ui_weak = ui.as_weak();
    let shared = state.clone();
    rt.spawn(async move {
        let progress_ui = ui_weak.clone();
        let progress_state = shared.clone();
        let mut last_emit = std::time::Instant::now() - Duration::from_millis(250);
        let download = updater::download_update(&info, move |downloaded, total| {
            if last_emit.elapsed() < Duration::from_millis(120) {
                return;
            }
            last_emit = std::time::Instant::now();
            let (fraction, label) = format_update_progress(downloaded, total);
            let ui2 = progress_ui.clone();
            let state2 = progress_state.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = ui2.upgrade() else { return };
                let st = state2.lock().unwrap();
                ui.set_update_progress(fraction);
                ui.set_update_progress_label(label.into());
                let _ = &st;
            });
        })
        .await;
        match download {
            Ok(bytes) => {
                {
                    let state2 = shared.clone();
                    let ui2 = ui_weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(ui) = ui2.upgrade() else { return };
                        let mut st = state2.lock().unwrap();
                        st.update_status = "installing".to_string();
                        st.update_progress = 1.0;
                        apply_update_dialog(&ui, &st);
                    });
                }
                let info_for_install = info.clone();
                let installed = tokio::task::spawn_blocking(move || {
                    updater::install_update(&bytes, &info_for_install)
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
                match installed {
                    Ok(installed) => {
                        let relaunch = updater::relaunch_path(&info, &installed);
                        let state2 = shared.clone();
                        let ui2 = ui_weak.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            let Some(ui) = ui2.upgrade() else { return };
                            let mut st = state2.lock().unwrap();
                            st.update_status = "restarting".to_string();
                            apply_update_dialog(&ui, &st);
                        });
                        // On Windows the NSIS installer is started in silent mode and
                        // relaunches Lumen itself after replacing the files; spawning the
                        // current executable here would race with the installer.
                        #[cfg(target_os = "windows")]
                        {
                            let _ = relaunch;
                            std::process::exit(0);
                        }
                        #[cfg(not(target_os = "windows"))]
                        match std::process::Command::new(&relaunch).spawn() {
                            Ok(_) => std::process::exit(0),
                            Err(error) => {
                                let message =
                                    format!("Could not restart {}: {error}", relaunch.display());
                                let state2 = shared.clone();
                                let ui2 = ui_weak.clone();
                                let _ = slint::invoke_from_event_loop(move || {
                                    let Some(ui) = ui2.upgrade() else { return };
                                    let mut st = state2.lock().unwrap();
                                    st.update_installing = false;
                                    st.update_status.clear();
                                    st.update_error = message;
                                    apply_update_dialog(&ui, &st);
                                });
                            }
                        }
                    }
                    Err(error) => {
                        let state2 = shared.clone();
                        let ui2 = ui_weak.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            let Some(ui) = ui2.upgrade() else { return };
                            let mut st = state2.lock().unwrap();
                            st.update_installing = false;
                            st.update_status.clear();
                            st.update_error = error;
                            apply_update_dialog(&ui, &st);
                        });
                    }
                }
            }
            Err(error) => {
                let state2 = shared.clone();
                let ui2 = ui_weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui2.upgrade() else { return };
                    let mut st = state2.lock().unwrap();
                    st.update_installing = false;
                    st.update_status.clear();
                    st.update_error = error;
                    apply_update_dialog(&ui, &st);
                });
            }
        }
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Runtime::new()?;
    let rt_handle = rt.handle().clone();
    // Best-effort refresh of the signed recipe catalog; the bundled/cached
    // catalog keeps search working offline or when the endpoint is missing.
    rt_handle.spawn(async {
        lumen_core::recipes::refresh_default_background().await;
    });

    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;

    let app = AppWindow::new()?;

    // Phase 1: open the database so the UI language and download folder are
    // known before the state is shared with background event handlers.
    let (db, mut settings) = rt.block_on(async {
        let db = lumen_core::db::Database::open(&dir)
            .await
            .map_err(|e| format!("Database error: {e}"))?;
        let settings = lumen_core::settings::load(&db).await;
        Ok::<_, String>((db, settings))
    })?;
    let saved_lang = Some(settings.language_index());
    apply_tool_settings(&settings);
    let lang = std::env::var("LUMEN_LANG")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .map(|v| v.rem_euclid(3))
        .or(saved_lang)
        .unwrap_or(0);
    settings.language = AppSettings::language_code(lang).to_string();
    let download_dir = effective_download_dir(&settings);
    let concurrency = settings.concurrent_downloads;

    // Phase 2: create the shared state, then hand an event sink that points at
    // it to the managers. `Core` is assembled from the same parts it would
    // open itself, with no backend split.
    let state_slot: Arc<Mutex<Option<SharedState>>> = Arc::new(Mutex::new(None));
    let events: Arc<dyn EventSink> = Arc::new(UiEvents {
        state: state_slot.clone(),
        ui: app.as_weak(),
    });
    let (core, initial_downloads, initial_torrents) = rt.block_on(async {
        let downloads = lumen_core::downloader::DownloadManager::with_backend(
            Some(db.clone()),
            events.clone(),
        );
        let torrents = lumen_core::torrent::TorrentManager::new(db.clone(), events.clone())
            .await
            .map_err(|e| format!("Torrent manager error: {e}"))?;
        let core = Arc::new(Core {
            db,
            downloads,
            torrents,
            events,
        });
        core.downloads.set_concurrency(concurrency).await;
        let downloads = lumen_core::downloader::get_downloads(&core.downloads)
            .await
            .unwrap_or_default();
        let torrents = core.torrents.get_all_torrents().await.unwrap_or_default();
        core.restore().await;
        Ok::<_, String>((core, downloads, torrents))
    })?;

    let platform = lumen_core::device::platform_info();
    let driver_examples = driver_examples_for(&platform);
    let state: SharedState = Arc::new(Mutex::new(AppState {
        core,
        rt: rt_handle,
        lang,
        category: 0,
        groups: Vec::new(),
        search_task: None,
        search_seq: 0,
        selected_group: None,
        pending_danger: None,
        toast_seq: 0,
        download_dir: download_dir.clone(),
        downloads: initial_downloads,
        torrents: initial_torrents,
        download_notified: Default::default(),
        torrent_notified: Default::default(),
        confirm_cancel: None,
        confirm_seq: 0,
        pending_toast: None,
        selected_download: None,
        selected_torrent: None,
        icon_dir: data_dir().join("icons"),
        icon_cache: Default::default(),
        icons_requested: Default::default(),
        platform,
        driver_tab: 0,
        driver_query: String::new(),
        driver_examples,
        driver_devices: Vec::new(),
        driver_devices_loaded: false,
        driver_devices_loading: false,
        driver_device_filter: String::new(),
        driver_class_filter: "all".to_string(),
        driver_selected_device: None,
        driver_results: Vec::new(),
        driver_searched_id: String::new(),
        driver_searching: false,
        driver_error_raw: None,
        driver_not_found: false,
        driver_seq: 0,
        install_phase: 0,
        install_plan: None,
        install_hardware_id: String::new(),
        install_stage: String::new(),
        install_log: Vec::new(),
        install_status: String::new(),
        install_message: String::new(),
        updates: None,
        updates_loading: false,
        updates_error: String::new(),
        updates_filter: String::new(),
        updates_install_open: false,
        updates_install_running: false,
        updates_install_done: 0,
        updates_install_total: 0,
        updates_install_current: String::new(),
        updates_install_log: Vec::new(),
        updates_install_error: String::new(),
        updates_install_finished: false,
        updates_install_success: false,
        updates_pending: Vec::new(),
        inventory: None,
        inventory_loading: false,
        inventory_error: String::new(),
        inventory_filter: String::new(),
        inventory_source: "all".to_string(),
        inventory_visible: 250,
        inventory_sort: 0,
        inventory_selected: None,
        history: Vec::new(),
        history_loaded: false,
        history_loading: false,
        settings_draft_dir: settings.download_dir.clone(),
        settings,
        update_checking: false,
        update_info: None,
        update_dialog_open: false,
        update_dialog_rendered: false,
        update_installing: false,
        update_progress: 0.0,
        update_progress_label: String::new(),
        update_status: String::new(),
        update_error: String::new(),
    }));
    *state_slot.lock().unwrap() = Some(state.clone());

    app.set_lang(lang);
    {
        let st = state.lock().unwrap();
        refresh_downloads(&app, &st);
    }
    app.set_app_version(env!("CARGO_PKG_VERSION").into());
    app.set_download_dir(state.lock().unwrap().download_dir.clone().into());
    app.set_platform_label(state.lock().unwrap().platform.platform_label.clone().into());
    {
        let st = state.lock().unwrap();
        apply_drivers_view(&app, &st);
        apply_install_dialog(&app, &st);
        apply_updates_view(&app, &st);
        apply_inventory_view(&app, &st);
        apply_history_view(&app, &st);
        apply_settings_view(&app, &st);
        apply_update_dialog(&app, &st);
        apply_updates_install_dialog(&app, &st);
    }

    // QA/screenshot helpers; normal launches use the persisted/default state.
    if let Ok(view) = std::env::var("LUMEN_VIEW") {
        if let Ok(view) = view.parse::<i32>() {
            app.set_current_view(view.clamp(0, 6));
        }
    }
    if std::env::var("LUMEN_DIALOG").is_ok_and(|v| v == "1") {
        app.set_dialog_rendered(true);
        app.set_dialog_open(true);
    }
    if let Ok(tab) = std::env::var("LUMEN_QA_DRIVER_TAB") {
        if let Ok(tab) = tab.parse::<i32>() {
            let mut st = state.lock().unwrap();
            st.driver_tab = tab.clamp(0, 2);
            apply_drivers_view(&app, &st);
        }
    }
    if std::env::var("LUMEN_QA_UPDATES_INSTALL").is_ok_and(|v| v == "1") {
        let app_weak = app.as_weak();
        let shared = state.clone();
        slint::Timer::single_shot(std::time::Duration::from_secs(4), move || {
            let Some(ui) = app_weak.upgrade() else { return };
            let pending: Vec<(String, String)> = {
                let st = shared.lock().unwrap();
                st.updates
                    .as_ref()
                    .map(|result| {
                        result
                            .updates
                            .iter()
                            .filter_map(|update| {
                                let command = update.update_command.clone()?;
                                if command.trim().is_empty() {
                                    None
                                } else {
                                    Some((update.name.clone(), command))
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
            open_updates_install(&ui, &shared, pending);
        });
    }

    let _ = slint::set_xdg_app_id("lumen");
    let tray = LumenTray::new()?;
    tray.set_lang(lang);
    {
        let app_weak = app.as_weak();
        tray.on_show_window(move || {
            if let Some(app) = app_weak.upgrade() {
                let _ = app.show();
                app.window().set_minimized(false);
                app.window().request_redraw();
            }
        });
    }
    {
        let app_weak = app.as_weak();
        let shared = state.clone();
        tray.on_check_updates(move || {
            if let Some(app) = app_weak.upgrade() {
                let _ = app.show();
            }
            check_updates(app_weak.clone(), shared.clone(), true);
        });
    }
    tray.on_quit_app(move || {
        let _ = slint::quit_event_loop();
    });
    let tray_weak = tray.as_weak();
    wire(&app, &state, &tray_weak);

    handle_view_changed(&app, &state, app.get_current_view());

    // Silent update check on startup (errors are ignored; manual check toasts).
    check_updates(app.as_weak(), state.clone(), false);

    if let Ok(query) = std::env::var("LUMEN_QA_QUERY") {
        if !query.is_empty() {
            app.set_query(query.clone().into());
            schedule_search(&app, &state, query, true);
        }
    }

    app.window().on_close_requested(|| {
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });

    app.run()?;
    // Keep the runtime and tray alive until the event loop exits.
    drop(tray);
    drop(rt);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(url: &str, source: &str, description: Option<&str>) -> SourceOption {
        SourceOption {
            id: "id".into(),
            title: "Title".into(),
            url: url.into(),
            source: source.into(),
            trust: TrustLevel::Verified,
            rating: 4,
            size: Some(1024),
            seeders: None,
            risk: "safe".into(),
            description: description.map(str::to_string),
            thumbnail: None,
            score: 1.0,
        }
    }

    #[test]
    fn formats_sizes_like_the_react_ui() {
        assert_eq!(format_bytes(None), "");
        assert_eq!(format_bytes(Some(0)), "");
        assert_eq!(format_bytes(Some(512)), "512 B");
        assert_eq!(format_bytes(Some(1024)), "1.0 KB");
        assert_eq!(format_bytes(Some(5 * 1024 * 1024)), "5.0 MB");
    }

    #[test]
    fn platform_badge_extension_matching_avoids_pkg_tar_zst() {
        assert!(contains_extension("tool-1.0.pkg", ".pkg"));
        assert!(!contains_extension("tool-1.0.pkg.tar.zst", ".pkg"));
        assert!(contains_extension("app.exe?download=1", ".exe"));
    }

    #[test]
    fn category_filter_matches_react_semantics() {
        assert!(matches_category(0, "anything"));
        assert!(matches_category(1, "app"));
        assert!(!matches_category(1, "document"));
        assert!(matches_category(2, "document"));
        assert!(matches_category(3, "video"));
        assert!(matches_category(3, "audio"));
        assert!(matches_category(3, "image"));
        assert!(!matches_category(3, "app"));
        assert!(matches_category(4, "archive"));
        assert!(matches_category(4, "other"));
        assert!(matches_category(5, "game"));
        assert!(!matches_category(5, "app"));
        assert!(!matches_category(1, "game"));
    }

    #[test]
    fn trust_and_language_labels_are_localized() {
        assert_eq!(trust_label(TrustLevel::Official, 0), "Official");
        assert_eq!(trust_label(TrustLevel::Official, 1), "Офіційне");
        assert_eq!(trust_label(TrustLevel::Verified, 2), "Проверенное");
        assert_eq!(trust_label(TrustLevel::Community, 1), "Спільнота");
        assert_eq!(lang_code(0), "en");
        assert_eq!(lang_from_code("uk"), Some(1));
        assert_eq!(lang_from_code("de"), None);
    }

    #[test]
    fn formats_eta_in_three_languages() {
        assert_eq!(format_eta(0, 100.0, 0), "");
        assert_eq!(format_eta(100, 0.0, 0), "");
        assert_eq!(format_eta(50, 100.0, 0), "ETA 1s");
        assert_eq!(format_eta(3600, 100.0, 0), "ETA 36s");
        assert_eq!(format_eta(6000, 100.0, 0), "ETA 1m 00s");
        assert_eq!(format_eta(50, 100.0, 1), "ще 1 с");
        assert_eq!(format_eta(6000, 100.0, 2), "ещё 1 мин 00 с");
    }

    #[test]
    fn rating_stars_are_clamped_to_five() {
        assert_eq!(rating_stars(0), "☆☆☆☆☆");
        assert_eq!(rating_stars(3), "★★★☆☆");
        assert_eq!(rating_stars(9), "★★★★★");
    }

    fn platform(platform: Platform, label: &str) -> PlatformInfo {
        PlatformInfo {
            platform,
            platform_label: label.to_string(),
            family: lumen_core::device::DistroFamily::Arch,
            driver_source: "Arch Linux packages".to_string(),
            install_command: "sudo pacman -U <file>".to_string(),
            available: true,
        }
    }

    fn driver_fixture(title: &str, urls: &[&str]) -> DriverDetail {
        DriverDetail {
            id: "drv-1".into(),
            title: title.into(),
            products: "Linux".into(),
            classification: "kernel module".into(),
            last_updated: "2026-12-01".into(),
            version: "580.1".into(),
            size_str: "2.0 MB".into(),
            size_bytes: Some(2_000_000),
            download_urls: urls.iter().map(|u| u.to_string()).collect(),
            hardware_id: "PCI\\VEN_10DE&DEV_1F95".into(),
            score: 9.5,
            source: "Arch Linux packages".into(),
            trust: TrustLevel::Official,
            risk: "safe".into(),
            install_command: "sudo pacman -U <file>".into(),
        }
    }

    fn device_fixture(name: &str, hw_ids: &[&str], problem: bool) -> DeviceItem {
        DeviceItem {
            name: name.into(),
            class: "Display".into(),
            hardware_ids: hw_ids.iter().map(|s| s.to_string()).collect(),
            manufacturer: "NVIDIA".into(),
            is_problem: problem,
            status: "".into(),
            driver_version: "".into(),
        }
    }

    #[test]
    fn source_levels_match_react_colors() {
        assert_eq!(source_level("pacman"), 0);
        assert_eq!(source_level("Zypper"), 0);
        assert_eq!(source_level("AUR"), 1);
        assert_eq!(source_level("DNF"), 2);
        assert_eq!(source_level("Flatpak"), 2);
        assert_eq!(source_level("Winget"), 2);
        assert_eq!(source_level("Snap"), 3);
        assert_eq!(source_level("APT"), 4);
        assert_eq!(source_level("Unknown"), 5);
    }

    #[test]
    fn driver_platform_copy_and_examples() {
        let linux = platform(Platform::Linux, "Linux");
        let windows = platform(Platform::Windows, "Windows");
        assert!(driver_subtitle(&linux, 0).contains("Arch Linux packages"));
        assert!(driver_subtitle(&linux, 1).contains("Arch Linux packages"));
        assert_eq!(driver_examples_for(&windows).len(), 3);
        assert_eq!(
            driver_examples_for(&linux),
            vec!["PCI\\VEN_10DE&DEV_1F95".to_string(), "10DE".to_string()]
        );
        assert!(driver_placeholder(&linux, 2).contains("10DE"));
        let mac = platform(Platform::Macos, "macOS");
        assert!(driver_subtitle(&mac, 0).contains("macOS"));
        assert!(driver_examples_for(&mac).is_empty());
    }

    #[test]
    fn driver_filename_mirrors_react_rules() {
        let linux = platform(Platform::Linux, "Linux");
        let windows = platform(Platform::Windows, "Windows");
        let with_dot = driver_fixture(
            "NVIDIA",
            &["https://cdn.example/nvidia-580.1.pkg.tar.zst?token=1"],
        );
        assert_eq!(driver_file_name(&with_dot, &linux), "nvidia-580.1.pkg.tar.zst");
        let encoded = driver_fixture("Some Driver", &["https://cdn.example/Some%20Driver.deb"]);
        assert_eq!(driver_file_name(&encoded, &linux), "Some Driver.deb");
        let bare = driver_fixture("NVIDIA Driver", &["https://cdn.example/download"]);
        assert_eq!(driver_file_name(&bare, &linux), "NVIDIA Driver");
        assert_eq!(driver_file_name(&bare, &windows), "NVIDIA Driver.cab");
        assert_eq!(percent_decode("a%2Fb%zz%"), "a/b%zz%");
    }

    #[test]
    fn update_and_history_labels_are_localized() {
        assert_eq!(updates_found_label(1, 0), "1 update available");
        assert_eq!(updates_found_label(3, 0), "3 updates available");
        assert_eq!(updates_found_label(3, 1), "Доступно оновлень: 3");
        assert_eq!(updates_found_label(2, 2), "Доступно обновлений: 2");

        use chrono::{TimeZone, Utc};
        let entry = SearchHistoryEntry {
            id: 1,
            query: "7zip".into(),
            category: Some("app".into()),
            result_count: 4,
            created_at: Utc.with_ymd_and_hms(2026, 12, 21, 14, 30, 0).unwrap(),
        };
        assert_eq!(
            history_detail(&entry, 0),
            "Apps · 4 results · 2026-12-21 14:30"
        );
        assert_eq!(
            history_detail(&entry, 1),
            "Програми · 4 результатів · 2026-12-21 14:30"
        );
        let one = SearchHistoryEntry {
            result_count: 1,
            category: Some("document".into()),
            ..entry.clone()
        };
        assert!(history_detail(&one, 0).starts_with("Documents · 1 result · "));
        assert!(history_detail(&one, 2).contains("1 результат"));
    }

    #[test]
    fn source_kind_uses_trust_and_provider() {
        let official = SourceOption {
            trust: TrustLevel::Official,
            source: "GitHub".into(),
            url: "https://github.com/mozilla/firefox/releases".into(),
            ..source("https://github.com/mozilla/firefox/releases", "GitHub", None)
        };
        assert_eq!(source_kind(&official), 0);
        let web = SourceOption {
            trust: TrustLevel::Community,
            ..source("https://example.com/app.exe", "Web", None)
        };
        assert_eq!(source_kind(&web), 1);
        let torrent = SourceOption {
            trust: TrustLevel::Community,
            ..source("magnet:?xt=urn:btih:abc", "Torrent", None)
        };
        assert_eq!(source_kind(&torrent), 2);
        let manager = SourceOption {
            trust: TrustLevel::Verified,
            ..source("https://flathub.org/apps/x", "Flathub", None)
        };
        assert_eq!(source_kind(&manager), 3);
        assert!(source_explanation(&official, 0).contains("Official source"));
    }

    #[test]
    fn device_class_keys_group_devices() {
        assert_eq!(device_class_key("Display controller"), "display");
        assert_eq!(device_class_key("Audio device"), "audio");
        assert_eq!(device_class_key("Network controller"), "network");
        assert_eq!(device_class_key("USB controller"), "storage");
        assert_eq!(device_class_key("HID Keyboard Device"), "input");
        assert_eq!(device_class_key("PCI bridge"), "other");
    }

    #[test]
    fn device_and_driver_models_localize() {
        let dev = device_fixture("GeForce RTX", &["PCI\\VEN_10DE&DEV_1F95"], true);
        assert!(device_matches(&dev, "geforce"));
        assert!(device_matches(&dev, "display"));
        assert!(device_matches(&dev, "10de"));
        assert!(!device_matches(&dev, "intel"));
        let problem = device_data(&dev, 1, 1);
        assert!(problem.is_problem);
        assert_eq!(problem.index, 1);
        assert_eq!(problem.class_tone, 0);
        assert_eq!(problem.status_label.as_str(), "Потрібна дія");
        assert_eq!(problem.hardware_id.as_str(), "PCI\\VEN_10DE&DEV_1F95");
        let no_id = device_fixture("Unknown", &[], false);
        let data = device_data(&no_id, 0, 0);
        assert!(!data.has_id);
        assert_eq!(data.hardware_id.as_str(), "No ID");
        assert_eq!(data.status_label.as_str(), "Working");
        assert!(!data.has_driver_version);

        let linux = platform(Platform::Linux, "Linux");
        let drv = driver_fixture("NVIDIA", &["https://cdn.example/nvidia.pkg.tar.zst"]);
        let data = driver_data(0, &drv, 0, &linux);
        assert!(data.best);
        assert!(data.can_install);
        assert_eq!(
            data.meta.as_str(),
            "Version: 580.1 · Date: 2026-12-01 · Size: 2.0 MB"
        );
        assert_eq!(data.action_label.as_str(), "Download");
        let windows = platform(Platform::Windows, "Windows");
        let data = driver_data(1, &drv, 2, &windows);
        assert!(!data.best);
        assert!(!data.can_install);
        assert_eq!(data.action_label.as_str(), "Скачать в приложение");
        assert_eq!(data.risk_label.as_str(), "Нет известных предупреждений");
    }

    #[test]
    fn update_filter_and_stage_labels() {
        let update = SoftwareUpdate {
            name: "vlc".into(),
            id: "vlc".into(),
            current_version: "3.0.20".into(),
            available_version: "3.0.21".into(),
            source: "pacman".into(),
            update_command: Some("sudo pacman -S vlc".into()),
        };
        assert!(update_matches(&update, ""));
        assert!(update_matches(&update, "vlc"));
        assert!(update_matches(&update, "pacman"));
        assert!(!update_matches(&update, "firefox"));
        assert_eq!(update_data(&update).source_level, 0);
        assert_eq!(update_data(&update).command.as_str(), "sudo pacman -S vlc");
        assert_eq!(
            stage_label("resolving", 0),
            "Checking the current package version…"
        );
        assert_eq!(
            stage_label("terminal", 1),
            "Відкриваю термінал для встановлення…"
        );
        assert_eq!(stage_label("", 0), "Working…");
    }

    #[test]
    fn update_progress_and_status_copy_are_localized() {
        let (fraction, label) = format_update_progress(512 * 1024, Some(1024 * 1024));
        assert!((fraction - 0.5).abs() < 0.001);
        assert_eq!(label, "512.0 KB / 1.0 MB · 50%");
        let (unknown_fraction, unknown_label) = format_update_progress(2048, None);
        assert_eq!(unknown_fraction, 0.0);
        assert_eq!(unknown_label, "2.0 KB");
        let (zero_fraction, _) = format_update_progress(10, Some(0));
        assert_eq!(zero_fraction, 0.0);
        assert_eq!(
            update_status_text("downloading", 0),
            "Downloading update…"
        );
        assert_eq!(
            update_status_text("installing", 1),
            "Встановлення оновлення…"
        );
        assert_eq!(update_status_text("restarting", 2), "Перезапуск Lumen…");
        assert_eq!(
            update_status_text("", 2),
            "Загрузка обновления…"
        );
    }

    #[test]
    fn effective_download_dir_uses_default_for_empty_setting() {
        let mut settings = AppSettings::default();
        assert_eq!(
            effective_download_dir(&settings),
            lumen_core::downloader::default_download_dir()
        );
        settings.download_dir = "/tmp/lumen-custom-downloads".into();
        assert_eq!(
            effective_download_dir(&settings),
            "/tmp/lumen-custom-downloads"
        );
        settings.download_dir = "   ".into();
        assert_eq!(
            effective_download_dir(&settings),
            lumen_core::downloader::default_download_dir()
        );
    }

    #[test]
    fn source_detail_keeps_official_and_file_like_descriptions() {
        let official = source("https://example.com", "Official", Some("  Windows 64-bit  "));
        assert_eq!(source_detail(&official), "Windows 64-bit");
        let file = source("https://example.com/app.deb", "GitHub", Some("app-1.2.deb"));
        assert_eq!(source_detail(&file), "app-1.2.deb");
        let prose = source("https://example.com/repo", "GitHub", Some("Source code repository"));
        assert_eq!(source_detail(&prose), "");
        let empty = source("https://example.com", "Web", Some("   "));
        assert_eq!(source_detail(&empty), "");
    }
}
