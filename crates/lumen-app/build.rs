// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("icons/lumen.ico");
        res.set("ProductName", "Lumen");
        res.set("FileDescription", "Lumen — Universal Search");
        res.set("CompanyName", "Lumen");
        res.set("LegalCopyright", "AGPL-3.0-or-later");
        res.compile().expect("failed to embed Windows icon and version info");
    }
    slint_build::compile("ui/app.slint").expect("failed to compile Slint UI");
}
