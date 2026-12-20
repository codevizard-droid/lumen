slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;

    // Application metadata comes from the core/backend.
    app.set_app_version(env!("CARGO_PKG_VERSION").into());
    app.set_download_dir(lumen_core::downloader::default_download_dir().into());
    app.set_platform_label(lumen_core::device::platform_info().platform_label.into());

    // QA/screenshot helpers; normal launches use the defaults (view 0, lang 0).
    if let Ok(lang) = std::env::var("LUMEN_LANG") {
        if let Ok(lang) = lang.parse::<i32>() {
            app.set_lang(lang.rem_euclid(3));
        }
    }
    if let Ok(view) = std::env::var("LUMEN_VIEW") {
        if let Ok(view) = view.parse::<i32>() {
            app.set_current_view(view.clamp(0, 6));
        }
    }
    if std::env::var("LUMEN_DIALOG").is_ok_and(|v| v == "1") {
        app.set_dialog_rendered(true);
        app.set_dialog_open(true);
    }

    app.run()
}
