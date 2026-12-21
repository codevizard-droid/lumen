slint::include_modules!();

use lumen_core::events::EventSink;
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
                }
            }
        }
        self.wake();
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

fn tile_from_group(index: usize, group: &FileGroup, lang: i32) -> Option<TileData> {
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
    Some(TileData {
        index: index as i32,
        title: group.title.clone().into(),
        icon_kind: icon_kind(&group.category),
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

fn source_data(source: &SourceOption, lang: i32) -> SourceData {
    let is_magnet = source.url.starts_with("magnet:");
    let action_label = if is_magnet {
        t(lang, "Add torrent", "Додати торрент", "Добавить торрент")
    } else {
        t(lang, "Download", "Завантажити", "Скачать")
    };
    let show_risk = source.risk != "safe";
    SourceData {
        source_label: source_label(&source.source, lang).into(),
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

/// Rebuild the visible tile model from cached groups for the active category.
fn refresh_tiles(ui: &AppWindow, st: &mut AppState) {
    let lang = st.lang;
    let category = st.category;
    let visible: Vec<TileData> = st
        .groups
        .iter()
        .enumerate()
        .filter(|(_, group)| matches_category(category, &group.category))
        .filter_map(|(index, group)| tile_from_group(index, group, lang))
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

                    // Persist history in the background; failures are non-fatal.
                    let core = st.core.clone();
                    let rt = st.rt.clone();
                    let history_query = query.clone();
                    let count = st.groups.len() as i64;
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

fn wire(ui: &AppWindow, state: &SharedState) {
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
        ui.on_lang_changed(move |lang| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.lock().unwrap();
            st.lang = lang;
            if !st.groups.is_empty() {
                refresh_tiles(&ui, &mut st);
            }
            if st.selected_group.is_some() {
                populate_sources(&ui, &mut st);
            }
            let core = st.core.clone();
            let rt = st.rt.clone();
            let code = lang_code(lang).to_string();
            rt.spawn(async move {
                let _ = core.db.set_setting("language", &code).await;
            });
            refresh_downloads(&ui, &st);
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
            let path = {
                let st = state.lock().unwrap();
                st.downloads
                    .iter()
                    .find(|task| task.id == id.as_str())
                    .map(|task| task.path.clone())
            };
            let Some(path) = path else { return };
            let ui = ui_weak.upgrade();
            if let Some(ui) = ui {
                // Stage 7 replaces this with a native file-manager reveal.
                let opened = open_in_file_manager(&path);
                if let Err(error) = opened {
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
}

/// Reveal a finished file in the system file manager. Stage 7 will replace this
/// small helper with a cross-platform native implementation.
fn open_in_file_manager(path: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let target = if path.is_empty() {
            return Err("File path is unknown".to_string());
        } else {
            std::path::PathBuf::from(path)
        };
        let program = if target.is_file() {
            "xdg-open"
        } else {
            "xdg-open"
        };
        let argument = if target.is_file() {
            target
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or(target)
        } else {
            target
        };
        std::process::Command::new(program)
            .arg(argument)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not open folder: {e}"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        Err("Reveal in file manager is not available yet on this platform.".to_string())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Runtime::new()?;
    let rt_handle = rt.handle().clone();

    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;

    let app = AppWindow::new()?;

    // Phase 1: open the database so the UI language and download folder are
    // known before the state is shared with background event handlers.
    let (db, saved_lang, download_dir) = rt.block_on(async {
        let db = lumen_core::db::Database::open(&dir)
            .await
            .map_err(|e| format!("Database error: {e}"))?;
        let saved_lang = db
            .get_setting("language")
            .await
            .ok()
            .flatten()
            .and_then(|code| lang_from_code(&code));
        let download_dir = db
            .get_setting("download_dir")
            .await
            .ok()
            .flatten()
            .filter(|dir| !dir.trim().is_empty())
            .unwrap_or_else(lumen_core::downloader::default_download_dir);
        Ok::<_, String>((db, saved_lang, download_dir))
    })?;

    let lang = std::env::var("LUMEN_LANG")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .map(|v| v.rem_euclid(3))
        .or(saved_lang)
        .unwrap_or(0);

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
        let downloads = lumen_core::downloader::get_downloads(&core.downloads)
            .await
            .unwrap_or_default();
        let torrents = core.torrents.get_all_torrents().await.unwrap_or_default();
        core.restore().await;
        Ok::<_, String>((core, downloads, torrents))
    })?;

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
    }));
    *state_slot.lock().unwrap() = Some(state.clone());

    app.set_lang(lang);
    {
        let st = state.lock().unwrap();
        refresh_downloads(&app, &st);
    }
    app.set_app_version(env!("CARGO_PKG_VERSION").into());
    app.set_download_dir(state.lock().unwrap().download_dir.clone().into());
    app.set_platform_label(lumen_core::device::platform_info().platform_label.into());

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

    wire(&app, &state);

    if let Ok(query) = std::env::var("LUMEN_QA_QUERY") {
        if !query.is_empty() {
            app.set_query(query.clone().into());
            schedule_search(&app, &state, query, true);
        }
    }

    app.run()?;
    // Keep the runtime alive until the event loop exits.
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
