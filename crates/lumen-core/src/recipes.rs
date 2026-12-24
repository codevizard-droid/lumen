// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Declarative site recipes and the signed remote catalog.
//!
//! A recipe describes how to search a site that is not covered by a dedicated
//! provider: a URL template (`{query}` / `{query_lower}` placeholders), an
//! optional CSS link selector, and include/exclude regular expressions for the
//! file links the page offers. A recipe is pure data, so new sites can be
//! shipped in a signed `recipes.json` catalog without releasing a new Lumen
//! version.
//!
//! Catalog updates use the same Minisign key as Lumen's self-update
//! (`UPDATE_PUBKEY`). The catalog is rejected unless the signature verifies;
//! malformed or unsigned catalogs are never loaded from disk.

use crate::updater::UPDATE_PUBKEY;
use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Default signed catalog endpoint (published with Lumen releases).
pub const RECIPES_ENDPOINT: &str =
    "https://github.com/codevizard-droid/lumen/releases/latest/download/recipes.json";

const BUNDLED_CATALOG: &str = include_str!("recipes_default.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    /// Search URL template; `{query}` and `{query_lower}` are replaced.
    pub search_url: String,
    /// CSS selector for offered links (default: `a[href]`).
    #[serde(default)]
    pub link_selector: Option<String>,
    /// Regular expressions; when non-empty a link must match at least one.
    #[serde(default)]
    pub include: Vec<String>,
    /// Regular expressions; a matching link is dropped.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// `official`, `verified` or `community` (default `community`).
    #[serde(default)]
    pub trust: Option<String>,
    /// Result category (default `app`).
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecipeCatalog {
    #[serde(default = "default_catalog_version")]
    pub version: u32,
    #[serde(default)]
    pub recipes: Vec<Recipe>,
}

fn default_catalog_version() -> u32 {
    1
}

impl RecipeCatalog {
    pub fn normalize(&mut self) {
        self.recipes.retain(|recipe| {
            !recipe.id.trim().is_empty()
                && !recipe.name.trim().is_empty()
                && recipe.search_url.contains("{query")
        });
        let mut seen = std::collections::HashSet::new();
        self.recipes.retain(|recipe| seen.insert(recipe.id.clone()));
    }
}

/// Parsed bundled catalog (always available, even offline).
pub fn bundled_catalog() -> RecipeCatalog {
    let mut catalog: RecipeCatalog =
        serde_json::from_str(BUNDLED_CATALOG).unwrap_or_else(|_| RecipeCatalog {
            version: 1,
            recipes: Vec::new(),
        });
    catalog.normalize();
    catalog
}

pub fn catalog_path(data_dir: &Path) -> PathBuf {
    data_dir.join("recipes.json")
}

/// Load the cached signed catalog when present and valid (overridden by
/// `LUMEN_RECIPES_FILE`), otherwise fall back to the bundled catalog.
pub fn load_catalog(data_dir: Option<&Path>) -> RecipeCatalog {
    if let Some(explicit) = std::env::var_os("LUMEN_RECIPES_FILE") {
        if let Ok(text) = std::fs::read_to_string(PathBuf::from(explicit)) {
            if let Ok(mut catalog) = serde_json::from_str::<RecipeCatalog>(&text) {
                catalog.normalize();
                return catalog;
            }
        }
    }
    if let Some(dir) = data_dir {
        if let Ok(text) = std::fs::read_to_string(catalog_path(dir)) {
            if let Ok(mut catalog) = serde_json::from_str::<RecipeCatalog>(&text) {
                catalog.normalize();
                if !catalog.recipes.is_empty() {
                    return catalog;
                }
            }
        }
    }
    bundled_catalog()
}

/// App data directory used by the Slint host (`LUMEN_DATA_DIR` override).
pub fn default_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("LUMEN_DATA_DIR") {
        return PathBuf::from(dir);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("com.lumen.search")
}

/// Verify a Minisign signature over a catalog and return the parsed catalog.
/// Accepts either a raw `.minisig` text or its base64 encoding.
pub fn verify_catalog(catalog_bytes: &[u8], signature: &str) -> Result<RecipeCatalog, String> {
    let pubkey_text = base64::engine::general_purpose::STANDARD
        .decode(UPDATE_PUBKEY.trim())
        .map_err(|error| format!("invalid update public key: {error}"))?;
    let pubkey_text = String::from_utf8(pubkey_text).map_err(|error| error.to_string())?;
    let public_key =
        PublicKey::decode(&pubkey_text).map_err(|error| format!("invalid public key: {error}"))?;

    let signature_text = if signature.contains("untrusted comment") {
        signature.trim().to_string()
    } else {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(signature.trim())
            .map_err(|error| format!("invalid recipe signature encoding: {error}"))?;
        String::from_utf8(bytes).map_err(|error| error.to_string())?
    };
    let signature = Signature::decode(&signature_text)
        .map_err(|error| format!("invalid recipe signature: {error}"))?;
    public_key
        .verify(catalog_bytes, &signature, true)
        .map_err(|error| format!("recipe catalog signature verification failed: {error}"))?;

    let mut catalog: RecipeCatalog =
        serde_json::from_slice(catalog_bytes).map_err(|error| format!("invalid catalog: {error}"))?;
    catalog.normalize();
    Ok(catalog)
}

/// Fetch `endpoint` and `endpoint.minisig`, verify the signature with the
/// Lumen update key, then atomically store the catalog in `data_dir`.
pub async fn refresh_catalog(
    client: &reqwest::Client,
    endpoint: &str,
    data_dir: &Path,
) -> Result<usize, String> {
    let catalog_response = client
        .get(endpoint)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !catalog_response.status().is_success() {
        return Err(format!(
            "recipe catalog returned HTTP {}",
            catalog_response.status()
        ));
    }
    let catalog_bytes = catalog_response
        .bytes()
        .await
        .map_err(|error| error.to_string())?;

    let signature_url = format!("{endpoint}.minisig");
    let signature_response = client
        .get(&signature_url)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !signature_response.status().is_success() {
        return Err(format!(
            "recipe signature returned HTTP {}",
            signature_response.status()
        ));
    }
    let signature = signature_response
        .text()
        .await
        .map_err(|error| error.to_string())?;

    let catalog = verify_catalog(&catalog_bytes, &signature)?;
    let count = catalog.recipes.len();
    std::fs::create_dir_all(data_dir).map_err(|error| error.to_string())?;
    let path = catalog_path(data_dir);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, &catalog_bytes).map_err(|error| error.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|error| error.to_string())?;
    Ok(count)
}

/// Best-effort startup refresh. Failures are silent: the bundled/cached
/// catalog keeps working offline.
pub async fn refresh_default(client: &reqwest::Client) {
    let endpoint = std::env::var("LUMEN_RECIPES_ENDPOINT").unwrap_or_else(|_| RECIPES_ENDPOINT.to_string());
    let dir = default_data_dir();
    let _ = refresh_catalog(client, &endpoint, &dir).await;
}

/// Convenience helper for adapters that do not depend on `reqwest` directly.
pub async fn refresh_default_background() {
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
    else {
        return;
    };
    refresh_default(&client).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_is_valid_and_nonempty() {
        let catalog = bundled_catalog();
        assert!(!catalog.recipes.is_empty());
        for recipe in &catalog.recipes {
            assert!(recipe.search_url.contains("{query"));
        }
    }

    #[test]
    fn invalid_signature_is_rejected() {
        let catalog = serde_json::to_vec(&bundled_catalog()).unwrap();
        let err = verify_catalog(&catalog, "not-a-signature").unwrap_err();
        assert!(!err.is_empty());
    }

    #[test]
    fn normalize_drops_broken_and_duplicate_recipes() {
        let mut catalog = RecipeCatalog {
            version: 1,
            recipes: vec![
                Recipe {
                    id: "a".into(),
                    name: "A".into(),
                    search_url: "https://x/{query}".into(),
                    link_selector: None,
                    include: vec![],
                    exclude: vec![],
                    trust: None,
                    category: None,
                    homepage: None,
                },
                Recipe {
                    id: "a".into(),
                    name: "A2".into(),
                    search_url: "https://y/{query}".into(),
                    link_selector: None,
                    include: vec![],
                    exclude: vec![],
                    trust: None,
                    category: None,
                    homepage: None,
                },
                Recipe {
                    id: "bad".into(),
                    name: "Bad".into(),
                    search_url: "https://z/static".into(),
                    link_selector: None,
                    include: vec![],
                    exclude: vec![],
                    trust: None,
                    category: None,
                    homepage: None,
                },
            ],
        };
        catalog.normalize();
        assert_eq!(catalog.recipes.len(), 1);
        assert_eq!(catalog.recipes[0].name, "A");
    }
}
