# ADR-008: File-first search, grouped tiles, and source trust levels

Status: APPROVED
Date: 2026-11-26
Record type: Prospective
Supersedes: ADR-002 (removed by owner decision; browser handoff and web pages are no longer part of the product)
Superseded by: —

## Context

The original v0.1 search returned a flat list of heterogeneous results. Some were
files (GitHub releases, Archive.org items, magnets), but Web results were pages:
selecting one opened the system browser. That made Lumen a search launcher and
asked the user to navigate a website, find the right button, and download the
file themselves.

The product vision is narrower and clearer: **the user searches for a file and
Lumen delivers the file**. Lumen is not a browser, not a torrent client, and not a
file manager. A page that must be opened in a browser is therefore not a result;
it is an implementation detail of discovery.

The owner also asked for a compact result surface: instead of many rows, show a
few file-centric tiles (about six). Opening a tile lists the available download
sources, with the official source first and the rest ordered by trust.

## Goals

- Never require the user to open a browser to obtain a file.
- Show files, not pages.
- Keep the result list short and readable: a handful of file tiles.
- Preserve provenance: the user can see every available source and its trust.
- Rank sources consistently: Official, then Verified, then Community.
- Keep the backend authoritative for source classification and ordering.
- Keep the provider model extensible: SourceForge, Softpedia, Winget, Flathub,
  and similar sources can be added without redesigning the UI.
- Preserve the existing HTTP download manager and risk warnings.

## Options Considered

### Option A — Keep Web pages and hand them to the browser

**Advantages**

- Broad coverage; anything findable on the web can be surfaced.
- No resolver work for pages.

**Disadvantages**

- Contradicts the product's core promise.
- Reintroduces deceptive download buttons, popups, and phishing exposure.
- Makes the browser an external dependency of the main flow.
- Produces a long, noisy result list with no clear file identity.

### Option B — Remove Web entirely, including discovery

**Advantages**

- Simplest model: only providers with structured file APIs remain.
- No scraping and no terms-of-service risk from search engines.

**Disadvantages**

- Loses a useful discovery path for direct file links.
- Removes information that could still help identify an artifact.
- Throws away a working provider instead of constraining it.

### Option C — File-first aggregation with trust-ranked sources (chosen)

**Advantages**

- The UI shows only files and file groups.
- Web can remain a discovery provider, but only direct file URLs are accepted;
  pages are discarded before they reach the UI.
- One tile can combine several sources for the same file.
- Trust is explicit and explainable.
- The source dialog gives the user a choice without exposing provider mechanics
  on the main screen.
- New providers fit the same model.

**Disadvantages**

- Grouping can merge results that are not the same file (false positives) or
  fail to merge the same file (false negatives).
- Web direct-file coverage is small; most search-engine hits are pages.
- A tile with one source still needs one extra click to download.
- Source trust is a classification, not a verification of the file contents.

## Decision

Adopt **file-first aggregation**.

1. **No browser handoff.** The app never opens a search result in the system
   browser. The only external action left is revealing a completed download in
   the file manager.
2. **Files only.** The Web provider is retained as a discovery source, but it
   emits a result only when the URL is a direct file from the maintained
   extension allowlist. HTML pages are dropped. The Web category is removed from
   the UI.
3. **Grouped tiles.** Results are grouped by normalised title into `FileGroup`
   values. The UI shows the six most relevant groups. Each tile shows the file
   name, its best trust level, a star rating, and whether an official source was
   found.
4. **Source dialog.** Opening a tile lists every source for that file, sorted by:
   Official first, then Verified, then Community; within a level by rating and
   relevance. The dialog shows size, seeders, risk, and a Download (or Copy
   magnet) action.
4a. **Vendor catalogue.** GitHub search is not a product catalogue: searching
   `chrome` there returns extensions, drivers, and helper libraries. A small
   static catalogue therefore maps popular product names (`google`, `chrome`,
   `firefox`, `telegram`, `7-zip`) to the vendor's own installer endpoint. These
   sources are `Official` and are used only when the cleaned query equals an
   alias, so `google` resolves to Chrome while `google earth` does not.
4b. **One source per file, not per page.** GitHub release pages are expanded
   into their individual assets, so a tile can offer Windows, macOS and Linux
   builds separately. Drivers, debug symbols, checksums and other build
   artefacts are filtered out. Vendor entries list 64-bit and 32-bit installers
   when the vendor publishes both.
5. **Trust levels.** The backend exposes a `TrustLevel` enum:
   - `Official` — the author's website, the author's GitHub, Winget, Flathub,
     Homebrew, or a Chocolatey package maintained by the author.
   - `Verified` — SourceForge, Softpedia, Archive.org, and popular mirrors.
   - `Community` — torrents, forums, third-party file hosts, and unknown sources.
6. **Ratings are display-only.** Official is five stars; Verified sources use
   three or four; Community sources use one or two. The enum is authoritative.
7. **Missing sources are roadmap items.** SourceForge and Softpedia are not
   implemented in this change. They are recorded as the next providers in
   `docs/ROADMAP.md`.
8. **Risk remains separate.** `safe` / `caution` / `danger` still describes the
   file and its source class. Trust describes the publisher. A `Verified`
   distributor can still deliver a dangerous executable, so the risk dialog
   remains.

### Scope and non-goals

- No in-app browser.
- No page results, browser handoff, or external search-result opening.
- No SourceForge or Softpedia provider in this change (they are next). The
  vendor catalogue is a small static list, not a general provider.
- No claim that a trust level is a malware-free guarantee.
- No change to the HTTP-only download engine or the in-memory task model.

## Rationale

The tile/source split solves the two competing needs: the main screen stays calm
and file-centric, while provenance and choice remain available one click deeper.
Grouping lets the same artifact from several providers appear as one result
instead of several near-duplicates. The trust enum gives the source list a
stable order without pretending that SourceForge or Archive.org verifies file
contents.

Keeping Web as a direct-file-only provider preserves a discovery path without
turning Lumen into a browser. If it yields nothing useful, it is invisible; if it
finds a direct archive or document, it becomes a Community source like any other.

## Consequences

### Positive

- The main screen contains files, not web pages.
- Users never leave the app to download a file.
- The result list is short and scannable.
- Source choice and provenance are explicit.
- Trust ordering is centralised in the backend and testable.
- The provider model is ready for SourceForge and Softpedia.

### Negative

- Grouping heuristics can be wrong; the user may see two tiles for one file or
  one tile for two different files.
- Web direct-file results are rare, so the Web provider may contribute little.
- A single-source tile requires opening the source dialog before downloading.
- Trust levels are editorial classifications and need maintenance as providers
  change.
- The vendor catalogue is curated by hand. Versioned URLs (7-Zip) must be
  refreshed when a new release appears.
- GitHub search results are treated as `Official` even when the repository is a
  third-party re-upload; the current provider cannot distinguish ownership.

### Risks

- **False grouping.** Two different files with similar names can share a tile.
  Mitigation: conservative similarity thresholds, year/version guards, and a
  visible source list before download.
- **Trust inflation.** Marking every GitHub result `Official` may overstate
  provenance. Mitigation: document the limitation and refine with author/repo
  matching when the provider supports it.
- **Hidden Web provider.** A direct file from an unknown host is `Community`;
  the user still sees the source name and risk before downloading.
- **Torrent dead end.** Torrent sources can only copy a magnet. Mitigation: keep
  the action explicit and labelled; do not pretend the file downloads in-app.
- **UI regression.** Replacing cards with tiles can hide useful metadata.
  Mitigation: keep size, rating, source count, and risk inside the source dialog.

## Related ADRs

- [ADR-001](ADR-001-tauri-over-electron.md) — the Rust/Tauri command boundary.
- [ADR-004](ADR-004-advisory-risk-labels.md) — risk labels remain separate from source trust.
- [ADR-005](ADR-005-federated-providers.md) — providers and local ranking.
- [ADR-006](ADR-006-http-only-downloads.md) — HTTP-only downloads; magnets are copied.
