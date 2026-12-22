// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;

    // Spike-only: pick the initial language for verification screenshots.
    if let Some(lang) = std::env::var("SPIKE_LANG")
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
    {
        app.set_lang(lang.rem_euclid(3));
    }

    let handle = app.as_weak();
    app.on_cycle_language(move || {
        if let Some(app) = handle.upgrade() {
            app.set_lang((app.get_lang() + 1) % 3);
        }
    });

    app.run()
}
