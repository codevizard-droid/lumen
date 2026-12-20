slint::include_modules!();

use lumen_core::events::NoopEvents;
use lumen_core::models::{FileGroup, GroupKind, ResolvedArtifact, SourceOption, TrustLevel};
use lumen_core::Core;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;

const SEARCH_DEBOUNCE_MS: u64 = 350;
const TOAST_VISIBLE_MS: u64 = 2800;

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
}

type SharedState = Arc<Mutex<AppState>>;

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
                Ok(_) => {
                    ui.set_source_open(false);
                    ui.set_risk_open(false);
                    let lang = state.lock().unwrap().lang;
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
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(ui) = ui_weak.upgrade() else { return };
                        ui.set_source_busy(-1);
                        ui.set_source_open(false);
                        let lang = shared.lock().unwrap().lang;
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
        });
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Runtime::new()?;
    let rt_handle = rt.handle().clone();

    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;

    let (core, saved_lang, download_dir) = rt.block_on(async {
        let core = Core::open(&dir, Arc::new(NoopEvents))
            .await
            .map_err(|e| format!("Failed to initialize Lumen backend: {e}"))?;
        let saved_lang = core
            .db
            .get_setting("language")
            .await
            .ok()
            .flatten()
            .and_then(|code| lang_from_code(&code));
        let download_dir = core
            .db
            .get_setting("download_dir")
            .await
            .ok()
            .flatten()
            .unwrap_or_else(lumen_core::downloader::default_download_dir);
        core.restore().await;
        Ok::<_, String>((core, saved_lang, download_dir))
    })?;

    let app = AppWindow::new()?;
    let lang = std::env::var("LUMEN_LANG")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .map(|v| v.rem_euclid(3))
        .or(saved_lang)
        .unwrap_or(0);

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
        download_dir,
    }));

    app.set_lang(lang);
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
