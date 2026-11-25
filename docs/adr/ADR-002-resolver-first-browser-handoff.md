# ADR-002: Resolver-first with browser handoff for human-facing pages

Status: PROPOSED
Date: 2026-11-25
Record type: Retrospective
Implemented in: v0.1.0 (2026-11-21)
Supersedes: —
Superseded by: —

## Context

Search results are heterogeneous. A single query can return:

- a GitHub repository page whose latest release contains platform-specific
  assets;
- an Internet Archive item page whose actual file is one of many files;
- a torrent magnet link;
- an arbitrary web page that may or may not be a direct file.

A download requires a direct artifact. There are two extremes:

1. **In-app browser:** render every result inside Lumen and let the user navigate
   to the download. This is consistent but turns Lumen into a browser with
   cookies, sessions, popups, phishing exposure, and a large attack surface.
2. **Pure resolver:** fetch and parse every result in the backend until a file is
   found. This gives the best one-click experience but requires scraping arbitrary
   sites, bypassing anti-bot measures, and accepting SSRF and terms-of-service
   risk.

v0.1.0 chose a source-aware middle path. This ADR records it.

## Goals

- One-click download when the artifact can be identified safely and legitimately.
- Never silently download an unknown page or execute content.
- Avoid building a general-purpose browser.
- Keep the privileged backend from becoming an open proxy.
- Respect provider APIs, terms, and rate limits.
- Provide a transparent fallback when resolution is not possible.
- Keep the interaction model explainable to the user.

## Options Considered

### Option A — In-app browser for every result

**Advantages**

- Consistent behaviour across sources.
- Users never leave the app.
- Pages that require cookies, logins, or JavaScript still work.

**Disadvantages**

- Huge attack surface: cookies, sessions, redirects, popups, downloads, phishing.
- Requires a browser engine and its update cadence.
- Contradicts the "not a browser" boundary and the small-footprint principle.
- Hard to distinguish a real download from a deceptive button.
- Authentication and tracking become Lumen's problem.

### Option B — Pure backend resolver for every result

**Advantages**

- Best possible one-click experience.
- Uniform UX; no browser handoff.
- Could extract metadata and direct links centrally.

**Disadvantages**

- Requires scraping arbitrary HTML, which is brittle and often against terms.
- Anti-bot systems, JavaScript rendering, and CAPTCHAs make it unreliable.
- SSRF and local-network access become trivial if URLs are not constrained.
- A general fetch proxy is a security and abuse liability.
- Encourages bypassing protections the project has committed to respect.

### Option C — Source-aware hybrid (chosen)

**Advantages**

- One-click for the sources where a documented API exists.
- No browser engine, no cookie jar, no login handling.
- Small, auditable resolver surface.
- Clear fallback: the system browser handles human-facing pages.
- Respects the "provenance is visible" principle: the user knows what happened.

**Disadvantages**

- Mixed interaction model: some results download, some open a browser, some copy
  a magnet.
- Coverage is limited by the quality of each provider's API.
- Direct-file detection for web results relies on an extension allowlist.
- Still requires strict URL validation to avoid becoming a proxy.
- Browser handoff loses in-app progress and history for those results.

### Option D — Always hand off to the browser

**Advantages**

- Safest and simplest.
- No resolver, no proxy, minimal backend surface.
- The browser handles pages, cookies, and downloads.

**Disadvantages**

- Removes the core value: in-app resolution and download.
- Users return to landing pages and deceptive buttons.
- No resume, provenance, or risk handling inside Lumen.
- Makes the product a thin search launcher.

## Decision

Adopt a **source-aware hybrid**:

1. **GitHub** results are resolved through the GitHub API to the latest release
   asset, preferring the current OS and known installer extensions. If no release
   exists, fall back to the default-branch source archive.
2. **Archive.org** results are resolved through the metadata API to the largest
   non-metadata file in the item.
3. **Web** results:
   - if the URL itself looks like a direct file from a maintained extension
     allowlist, resolve and download it;
   - otherwise, open it in the system browser.
4. **Torrent** results expose a magnet link; v0.1 copies it to the clipboard and
   does not download it (see ADR-006).
5. The resolver is **not** a general-purpose proxy. It must only operate on
   sources it explicitly supports, with URL validation and network boundaries
   (tracked as a hardening gap: SEC-102).

### Scope and non-goals

- No in-app browser.
- No scraping of arbitrary sites to find download buttons.
- No bypassing logins, paywalls, CAPTCHAs, or anti-bot protections.
- No silent download of a page that is not a recognised file.
- No automatic opening or execution of downloaded files.

## Rationale

The hybrid preserves the product's core promise for the sources where it can be
done safely and keeps the project out of the browser business. GitHub and
Archive.org provide APIs designed for this use; they are the high-value,
high-confidence cases. For the open web, handing the page to the user's browser is
more honest than pretending Lumen can safely resolve every site.

This also keeps the privileged surface small. A resolver that accepts arbitrary
URLs is effectively a proxy, and a proxy inside a desktop app is an SSRF and abuse
magnet. The decision is therefore as much about what Lumen refuses to fetch as
about what it fetches.

## Consequences

### Positive

- One-click downloads for the most important sources.
- No embedded browser engine, cookie jar, or login state.
- A small, inspectable resolver with explicit source support.
- Clear, explainable fallbacks for the user.
- Compatibility with the "local-first, no backend" architecture.
- Lower legal and terms-of-service exposure than arbitrary scraping.

### Negative

- The UX is inconsistent by design: download, open, or copy depending on source.
- Web coverage is limited; many results leave the app.
- The resolver breaks when GitHub or Archive change their APIs.
- Direct-file detection is duplicated in the frontend (`isDirectFile`) and must
  stay in sync with the backend.
- GitHub's unauthenticated rate limit constrains resolution.
- The Archive "largest file" heuristic can select the wrong artifact.

### Risks

- **SSRF / local-network access.** The Tauri command currently accepts arbitrary
  URL and source values from the webview. A compromised UI could ask the backend
  to fetch internal services. Mitigation: strict scheme/host validation, private
  address blocking, redirect caps, and source allowlists (SEC-102).
- **Malicious or wrong asset.** A resolver can select a malicious `.exe` or the
  wrong file. Mitigation: risk evaluation on the resolved artifact, provenance
  display, checksums, and confirmation (ADR-004, M4).
- **Provider terms.** Automated resolution may violate a source's terms.
  Mitigation: prefer official APIs, review each source, and remove sources that
  prohibit it.
- **Path traversal / arbitrary writes.** `saveDir` and filenames must be confined
  and sanitised (SEC-104, DL-102).
- **Silent fallback to a page or source ZIP.** The default-branch ZIP fallback can
  surprise users who expected an installer. The Archive resolver returns the item
  page when metadata fails, and non-Web sources do not check that the resolved URL
  is a file — so an HTML page can be saved as a download. Mitigation: validate the
  resolved artifact and content type, label the artifact, and show the final
  filename before download (RES-101).

## Related ADRs

- [ADR-001](ADR-001-tauri-over-electron.md) — the Rust backend boundary.
- [ADR-004](ADR-004-advisory-risk-labels.md) — risk must be evaluated on the resolved artifact.
- [ADR-005](ADR-005-federated-providers.md) — where results come from.
- [ADR-006](ADR-006-http-only-downloads.md) — what happens after resolution.
