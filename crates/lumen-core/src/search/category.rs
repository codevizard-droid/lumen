// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! File-type classification shared by search providers, the grouping layer
//! and the desktop UI.
//!
//! Categories are deliberately broad because they drive both the badge on a
//! result tile and the category pills in the toolbar: `app`, `game`,
//! `document`, `video`, `audio`, `image`, `archive`, `other`.
//!
//! Games used to be indistinguishable from apps: a Mindustry `.jar` or
//! `.exe` was classified as `app`, so the tile read "Apps" and the Games
//! filter could never find it. Classification now checks game extensions,
//! hosting platforms and game-related keywords in the name/description/URL.

/// Extensions that are specific to games, game saves or game engines.
const GAME_EXTENSIONS: &[&str] = &[
    ".minds",  // Mindustry save
    ".nsp",    // Nintendo Switch package
    ".xci",    // Nintendo Switch cartridge
    ".cia",    // Nintendo 3DS package
    ".3ds",
    ".gba",
    ".gbc",
    ".nds",
    ".wad",
    ".pk3",    // Quake / Doom map package
    ".love",   // LÖVE game package
    ".swf",
    ".nes",
    ".sfc",
    ".smc",
    ".rom",
];

/// Hosts that only distribute games or game modifications.
const GAME_HOSTS: &[&str] = &[
    "itch.io",
    "store.steampowered.com",
    "steamcommunity.com",
    "steampowered.com",
    "gog.com",
    "epicgames.com",
    "gamejolt.com",
    "moddb.com",
    "nexusmods.com",
    "curseforge.com",
    "gamespot.com",
    "opengameart.org",
];

/// Whole words that reliably indicate a game or a game build. Matching is
/// done on alphanumeric tokens so `Mindustry-146.jar`, `mindustry.exe` and
/// `Mindustry` all match while unrelated words that merely contain a
/// substring do not.
const GAME_WORDS: &[&str] = &[
    "mindustry",
    "minecraft",
    "terraria",
    "factorio",
    "veloren",
    "godot",
    "gamemaker",
    "game",
    "games",
    "gaming",
    "gameplay",
    "gamer",
    "modpack",
    "mods",
    "gmod",
    "openra",
    "0ad",
    "openttd",
    "doom",
    "quake",
    "stardew",
    "celeste",
    "hollowknight",
    "isaac",
    "undertale",
    "amongus",
];

fn tokens(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| token.to_ascii_lowercase())
}

/// `true` when `text` contains a word that identifies a game.
pub fn looks_like_game(text: &str) -> bool {
    tokens(text).any(|token| GAME_WORDS.contains(&token.as_str()))
}

/// `true` when the URL points at a game save/package or a game-only host.
pub fn url_looks_like_game(url: &str) -> bool {
    let lower = url.to_lowercase();
    if GAME_EXTENSIONS.iter().any(|ext| lower.ends_with(ext)) {
        return true;
    }
    if let Ok(parsed) = reqwest::Url::parse(url) {
        if let Some(host) = parsed.host_str() {
            let host = host.trim_start_matches("www.");
            if GAME_HOSTS.iter().any(|game_host| host == *game_host || host.ends_with(&format!(".{game_host}"))) {
                return true;
            }
        }
        if let Some(segment) = parsed.path_segments().and_then(|mut s| s.next_back()) {
            if looks_like_game(segment) {
                return true;
            }
        }
        if let Some(query) = parsed.query() {
            if looks_like_game(query) {
                return true;
            }
        }
    }
    looks_like_game(url)
}

/// Category for a direct download URL, derived from its extension and host.
pub fn category_for_url(url: &str) -> &'static str {
    let path = url.to_lowercase();
    // Media pages handled by yt-dlp are audio/video results even though the
    // URL has no file extension.
    if crate::ytdlp::supports_url(url) {
        return crate::ytdlp::category_for_url(url);
    }
    if [".mp4", ".mkv", ".webm", ".avi", ".mov", ".flv", ".wmv"]
        .iter()
        .any(|e| path.ends_with(e))
    {
        "video"
    } else if [".mp3", ".flac", ".wav", ".ogg", ".m4a"]
        .iter()
        .any(|e| path.ends_with(e))
    {
        "audio"
    } else if [".pdf", ".epub", ".txt", ".doc", ".docx", ".mobi", ".djvu"]
        .iter()
        .any(|e| path.ends_with(e))
    {
        "document"
    } else if [".jpg", ".jpeg", ".png", ".gif", ".bmp", ".webp", ".svg"]
        .iter()
        .any(|e| path.ends_with(e))
    {
        "image"
    } else if GAME_EXTENSIONS.iter().any(|ext| path.ends_with(ext)) || url_looks_like_game(url) {
        // A game save/installer wins over the generic executable mapping: a
        // Mindustry `.jar` or save is a game, not an app.
        "game"
    } else if [
        ".exe",
        ".msi",
        ".appimage",
        ".deb",
        ".rpm",
        ".dmg",
        ".pkg",
        ".apk",
        ".jar",
        ".bin",
        ".iso",
        ".zip",
        ".7z",
        ".rar",
        ".tgz",
    ]
    .iter()
    .any(|e| path.ends_with(e))
    {
        "app"
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_are_not_classified_as_apps() {
        assert_eq!(category_for_url("https://github.com/Anuken/Mindustry/releases/download/v146/Mindustry.jar"), "game");
        assert_eq!(category_for_url("https://example.com/saves/world.minds"), "game");
        assert_eq!(category_for_url("https://itch.io/games/example"), "game");
        assert!(looks_like_game("Download Mindustry for Linux"));
        assert!(!looks_like_game("gamepad driver"));
    }

    #[test]
    fn ordinary_media_still_maps_correctly() {
        assert_eq!(category_for_url("https://example.com/clip.mp4"), "video");
        assert_eq!(category_for_url("https://example.com/song.flac"), "audio");
        assert_eq!(category_for_url("https://example.com/book.pdf"), "document");
        assert_eq!(category_for_url("https://example.com/photo.png"), "image");
        assert_eq!(category_for_url("https://example.com/setup.exe"), "app");
        assert_eq!(category_for_url("https://example.com/misc"), "other");
    }
}
