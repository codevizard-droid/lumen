// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

fn main() {
    // Recompile the embedded SQLx migrations whenever the folder changes.
    println!("cargo:rerun-if-changed=migrations");
}
