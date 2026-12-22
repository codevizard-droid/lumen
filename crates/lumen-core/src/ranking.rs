// Copyright (C) 2024-2026 Lumen Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::models::SearchResult;

/// Scores a result against the user query using fuzzy matching and keyword coverage.
/// Higher is better (max 100).
pub fn score_result(result: &mut SearchResult, query: &str) {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        result.score = 0.0;
        return;
    }

    let title = result.title.to_lowercase();
    let description = result.description.as_deref().unwrap_or("").to_lowercase();

    let lev = strsim::normalized_levenshtein(&q, &title);
    let jw = strsim::jaro_winkler(&q, &title);

    let words: Vec<&str> = q.split_whitespace().collect();
    let match_ratio = if words.is_empty() {
        0.0
    } else {
        words.iter().filter(|w| title.contains(**w)).count() as f64 / words.len() as f64
    };

    let desc_ratio = if description.is_empty() {
        0.0
    } else {
        words.iter().filter(|w| description.contains(**w)).count() as f64 / words.len() as f64
    };

    let mut score = (lev * 40.0) + (jw * 30.0) + (match_ratio * 25.0) + (desc_ratio * 5.0);

    if title == q {
        score = 100.0;
    } else if title.contains(&q) {
        score = (score + 15.0).min(99.0);
    }

    result.score = score.clamp(0.0, 100.0);
}
