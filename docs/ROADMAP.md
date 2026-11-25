# Lumen — Roadmap

| | |
|---|---|
| **Status** | Draft v0.2 — awaiting owner approval |
| **Last updated** | 2026-11-25 |
| **Current release** | 0.1.1 (2026-11-22) |
| **Planning horizon** | 0.2 → 1.0 |
| **Companion documents** | [PROJECT_VISION.md](PROJECT_VISION.md), [adr/INDEX.md](adr/INDEX.md) |

> **Documentation gate:** this roadmap is part of the documentation baseline.
> Until the vision, roadmap, and first ADRs are approved by the owner, **no new
> features are started**. The only work in scope is documentation, questions,
> and approval updates.

---

## 1. How to read this roadmap

- **Now / Next / Later** describe confidence, not dates. Dates are added only when capacity and dependencies are known.
- **P0** — correctness, safety, trust, or a blocker for daily use.
- **P1** — important reliability or product value.
- **P2** — enabling work or polish.
- **S / M / L** — rough size (hours / days / weeks), not a commitment.
- **Gate** — an ADR or owner decision that must exist before implementation.
- Every architectural change needs an approved ADR. Small fixes and copy changes do not.
- This roadmap does not override the [vision](PROJECT_VISION.md). If they conflict, the vision wins and the conflict is reported.

---

## 2. Current state

### 2.1 What shipped in v0.1.1

| Area | Shipped |
|---|---|
| **Search** | Live fan-out to GitHub repositories, Internet Archive, a public BitTorrent index (apibay), and DuckDuckGo HTML results. Local lexical ranking. Global cap of 150 results. |
| **Resolution** | GitHub → latest release asset chosen by OS/extension preference, with default-branch ZIP fallback. Archive.org → largest non-metadata file in the item. Other sources pass through. |
| **Downloads** | HTTP/HTTPS streaming in Rust, Range-based resume from the existing file size, live progress events, pause/resume/cancel, filename sanitisation. Default folder is the OS Downloads directory with a `Lumen` subfolder (`Downloads/Lumen`). |
| **Tests** | `cargo test --lib` in CI on Linux and Windows; a portable download-directory test; network-gated smoke tests for search and download (`--ignored`). |
| **Safety** | Heuristic `safe` / `caution` / `danger` labels, source badges, explicit confirmation dialog for `danger`. |
| **UI** | React 19 + TypeScript + Tailwind 4 + Framer Motion. Search bar, category pills, result cards, download drawer, risk dialog, keyboard shortcuts (`Ctrl/Cmd+K`, `Ctrl/Cmd+J`, `Esc`). |
| **Packaging** | Linux `.deb`, `.AppImage`, user-level `tar.gz` + `install.sh`; Windows NSIS `.exe` and `.msi`; CI release workflow with SHA-256 checksums. |
| **Platforms** | Linux and Windows are built and released. macOS is not covered by CI or installers. |

### 2.2 Architecture at a glance

```
React UI (src/)
   │  Tauri commands + events
   ▼
Rust core (src-tauri/src/)
   ├─ search/         SearchProvider trait + GitHub / Archive / Torrent / Web
   ├─ ranking.rs      lexical relevance (Levenshtein + Jaro-Winkler + keyword coverage)
   ├─ resolver.rs     source-aware page → direct asset resolution
   ├─ downloader.rs   in-memory task manager + streaming HTTP engine
   └─ security.rs     heuristic risk labels
```

Key records: [ADR-001](adr/ADR-001-tauri-over-electron.md), [ADR-002](adr/ADR-002-resolver-first-browser-handoff.md), [ADR-003](adr/ADR-003-no-persistence-in-v0.1.md), [ADR-004](adr/ADR-004-advisory-risk-labels.md), [ADR-005](adr/ADR-005-federated-providers.md), [ADR-006](adr/ADR-006-http-only-downloads.md).

### 2.3 Known limitations and gaps

This is an honest inventory. Most items are deliberate v0.1 trade-offs; some are defects.

| Area | Gap | Impact | Tracked by |
|---|---|---|---|
| **Trust** | Risk is assessed on the search result (for GitHub: the repository page), **before** the concrete release asset is resolved. A GitHub repo whose latest release is an `.exe` is shown as `safe`. | False assurance; the risk dialog can be skipped for an executable. | TRUST-102 |
| **Trust** | UI renders `safe` as **"Verified source"** although nothing is verified. | Directly contradicts the vision's honesty principle. | TRUST-101 |
| **Trust** | Archive.org results are hardcoded `safe`; torrent results are hardcoded `caution`. A torrent containing an `.exe` is only `caution`; a Web result with a non-executable file is `safe`. | Inconsistent matrix; dangerous files can bypass the confirmation dialog. | TRUST-102 |
| **Trust** | No checksum, signature, or reputation verification. | Users cannot confirm integrity beyond TLS. | M4 |
| **Security** | `tauri.conf.json` sets `"csp": null`. | No content security policy; a UI injection has more room. | SEC-101 |
| **Security** | `resolve_download` and `start_download` accept arbitrary URLs from the webview; no scheme/host allowlist, no private-network blocking, no redirect cap. | SSRF / local-network access if the webview is compromised. | SEC-102 |
| **Security** | `openUrl` accepts arbitrary values; external scheme handling is not allowlisted. | Potential to launch unintended handlers. | SEC-103 |
| **Security** | `saveDir` is not constrained to a downloads root; path traversal depends on frontend discipline. | A compromised UI could write outside the intended folder. | SEC-104 |
| **Downloads** | Files are opened in append mode and resumed by length; there is no `.part` file, no atomic rename, and no collision policy. Downloading the same name twice can append to an existing file. | Corrupted or duplicated files; false "completed" state. | DL-102 |
| **Downloads** | Cancel deletes the partial file immediately; pause keeps it. The distinction is not explained in the UI. | Accidental data loss; confusing semantics. | DL-103 |
| **Downloads** | No queue, concurrency limit, retry, or backoff; a failed task stays failed until manually resumed. | Poor behaviour on slow/unstable networks and with many files. | DL-104 |
| **Downloads** | No disk-space preflight, no maximum size, no Content-Type validation. | Late failures; surprise disk usage. | DL-105 |
| **Downloads** | State is in memory only. History and paused tasks are lost on restart. | Users cannot resume yesterday's download or see what completed. | ADR-003, M2 |
| **Search** | One slow provider can hold the whole search for up to the 20 s client timeout. | Perceived hangs; no partial results. | SRCH-101 |
| **Search** | Provider errors are written to stderr and otherwise disappear. | The UI cannot distinguish "no results" from "provider down". | SRCH-101 |
| **Search** | `category` is sent as `null` by the UI and ignored by the backend; filtering is client-side only. | Wasted provider quota; confusing API contract. | SRCH-102 |
| **Search** | No deduplication, no stable tie-breaking, no pagination. | Duplicate cards; arbitrary order for equal scores; hard 150 cap. | SRCH-102 |
| **Search** | Ranking is lexical only; no source prior, popularity, or freshness. | Poor ordering for ambiguous queries. | SRCH-103 |
| **Search** | GitHub's unauthenticated API is limited to 60 requests/hour. | Frequent empty GitHub sections for heavy users. | SRCH-104 |
| **Search** | DuckDuckGo HTML scraping and apibay are brittle and terms-sensitive. | Provider breakage; legal/ToS risk. | ADR-005, M3 |
| **Search** | No provider fixtures or contract tests. | Regressions are discovered by users. | QUAL-101 |
| **Quality** | Tests cover the download directory and live smoke paths, but there is no unit coverage for ranking, risk classification, resolver parsing, or URL validation; CI has no `cargo fmt`/`clippy` gate. | Refactors are unsafe; regressions are cheap. | QUAL-101, QUAL-102 |
| **Distribution** | Windows installers are unsigned (signing scripts exist but the CI steps are commented out). | SmartScreen warnings; lower trust. | DIST-101 |
| **Distribution** | No auto-update, no macOS build, no notarisation. | Users stay on old versions; platform gap. | M5 |
| **Governance** | No `LICENSE`, `CONTRIBUTING`, or `SECURITY` file. | The repository is public but not legally open source; contribution terms are unclear. | ADR-007 |
| **Docs** | No `docs/` baseline before this change; README duplicates roadmap claims. | Drift and overpromising. | DOC-101 |

### 2.4 Documentation baseline

Created on 2026-11-25, pending owner approval:

- `PROJECT_VISION.md` — purpose, principles, boundaries, open questions.
- `ROADMAP.md` — this file.
- `adr/INDEX.md` — status model, workflow, decision map, compliance notes.
- `ADR-001…ADR-006` — retrospective records of decisions already present in v0.1.x (PROPOSED until the owner approves the record).
- `ADR-007` — prospective licence decision (PROPOSED).

Still missing and needed before 1.0: `LICENSE`, `CONTRIBUTING.md`, `SECURITY.md`, a threat model, and a provider acceptance checklist.

---

## 3. Next tasks (Now)

### 3.1 G0 — Documentation gate (blocking)

| ID | Task | Done when | Owner |
|---|---|---|---|
| G0-1 | Review and approve the vision, roadmap, and ADR index. | Statuses change from draft/PROPOSED to approved. | Project owner |
| G0-2 | Decide the licence in ADR-007. | ADR-007 is APPROVED or REJECTED; if approved, `LICENSE` is added. | Project owner |
| G0-3 | Answer the open questions in the vision (platforms, torrent, verification, sustainability). | Answers are recorded in the vision/roadmap; affected ADRs are updated. | Project owner |

No feature work starts before G0-1. G0-2/G0-3 can proceed in parallel with documentation review.

### 3.2 P0 — v0.2 "Trustworthy downloads"

These are the first implementation tasks after the documentation gate. They reduce risk before adding features.

| ID | Task | Outcome | Size | Gate |
|---|---|---|---|---|
| **TRUST-101** | Replace "Verified source" with "No known warnings"; add a legend/tooltip explaining every label. | No label implies verification that did not happen. | S | ADR-004 |
| **TRUST-102** | Centralise the risk matrix; make the resolver return the final URL, filename, and content type; evaluate risk on that artifact and take the maximum of result-level and artifact-level risk. Make unattributed executable files `danger`; attributed executables `caution`; enforce danger in the backend; document the matrix; add table-driven tests. | A GitHub/Archive/torrent `.exe` cannot be downloaded without the correct friction. | M | ADR-004 |
| **DL-102** | Download to `<name>.part`, stream into it, `fsync` + atomic rename on completion; resume only from a matching `.part`; collision policy `name (1).ext`; never append to a completed file. Add tests with a local HTTP server. | No silent corruption or duplication. | M | ADR-006 |
| **DL-103** | Define pause/resume/cancel semantics in UI and code: pause keeps `.part`; cancel removes only the partial file after confirmation; completed files are never deleted by "cancel". | No accidental data loss. | S | ADR-006 |
| **DL-104** | Add a bounded queue (default 3 concurrent), retry with backoff (3 attempts), and explicit error states. | Stable behaviour with many downloads and flaky networks. | M | ADR-006 |
| **DL-105** | Preflight available disk space and a configurable maximum size; reject obviously wrong Content-Types. | Fail early with a clear message. | S | ADR-006 |
| **SEC-101** | Replace `"csp": null` with a strict CSP that still allows Tauri IPC and required images; verify dev and production builds. | Reduced injection surface. | S | ADR-001 |
| **SEC-102** | Add a URL validation layer for resolve/download: `http`/`https` only; block loopback, private, link-local, and metadata addresses; cap redirects; source-specific host allowlists for resolvers; tests. | No SSRF or arbitrary scheme access from the webview. | M | ADR-002 |
| **SEC-103** | Allowlist external URL schemes (at minimum `https`/`http`) before calling `openUrl`; show the destination. | No unintended handler launches. | S | ADR-002 |
| **SEC-104** | Confine `saveDir` to a configured downloads root (or an OS picker result); reject `..` and absolute escapes; tests. | Downloads cannot write outside the chosen folder. | S | ADR-006 |
| **RES-101** | Validate the resolved artifact before download: require a direct-file URL or a known content type; never download an HTML error/landing page for GitHub/Archive; surface a clear "could not resolve" error. | No HTML files masquerading as downloads. | M | ADR-002 |
| **SRCH-101** | Per-provider timeout (start with 8 s), return partial results, surface provider status (ok/timeout/error) in the UI. | One slow provider cannot freeze the search. | M | ADR-005 |
| **SRCH-102** | Pass `category` to the backend and apply it per provider (or document why it stays client-side); deduplicate by canonical URL; stable tie-break. | Less wasted quota; cleaner results. | M | ADR-005 |
| **QUAL-101** | Unit tests for ranking, risk matrix, URL validation, resolver parsing (fixtures), and download state transitions. | Core logic is protected by tests. | M | — |
| **QUAL-102** | CI gates: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `tsc --noEmit`, `npm run build`, dependency audit. | Regressions fail CI, not users. | S | — |
| **DOC-101** | Truth pass on README: link the docs, correct the torrent claims, remove duplicated roadmap claims. | No public claim contradicts the docs. | S | G0-1 |
| **DOC-102** | Add `LICENSE` (after ADR-007), `SECURITY.md`, `CONTRIBUTING.md`. | Legal and contribution terms are explicit. | S | ADR-007 |

### 3.3 P1 — v0.2/v0.3 reliability and UX

| ID | Task | Outcome | Gate |
|---|---|---|---|
| SRCH-103 | Ranking calibration: source prior, exact-title boost, popularity signals already present, tests with a fixture set. | Better ordering for ambiguous queries. | ADR-005 |
| SRCH-104 | Optional GitHub token stored in the OS keychain; clear rate-limit messaging. | Higher GitHub limits without embedding secrets. | Secret-storage ADR |
| SRCH-105 | Provider health panel and per-provider toggles; exponential backoff on 429/5xx. | Users understand and control providers. | ADR-005 |
| SRCH-106 | "Load more" / pagination; per-provider caps; cache recent queries in memory (no disk history by default). | Less truncated discovery. | ADR-005 |
| DL-106 | Smoothed speed calculation; per-download and global bandwidth limits. | Readable progress; less network contention. | ADR-006 |
| DL-107 | OS notification on completion; "open file" and "show in folder" with confirmation. | Better completion workflow. | — |
| DL-108 | Download deduplication by URL/hash; warn before overwriting. | No duplicate downloads. | ADR-006 |
| UX-101 | Settings screen: download folder, concurrency, provider toggles, token, language. | User control. | Persistence ADR |
| UX-102 | Provenance panel: source, resolver path, final URL, timestamp, risk rationale. | Trust through explainability. | ADR-002 |
| UX-103 | Accessibility audit: keyboard navigation, focus order, contrast, reduced motion, screen-reader labels. | Usable by more people. | — |
| UX-104 | Localisation (start with English + Ukrainian), externalised strings, pluralisation. | Reach and contributor access. | — |
| VER-101 | Show SHA-256 of downloaded files; compare with publisher checksums where available (Archive metadata, release notes). | Real, specific verification. | Verification ADR |
| VER-102 | Signature verification for projects that publish signatures; display signer identity. | Stronger provenance where possible. | Verification ADR |
| VER-103 | Optional VirusTotal integration with a user-provided key; hash lookup first, explicit upload consent, off by default. | Extra signal without silent uploads. | Verification ADR |
| DIST-101 | Sign Windows installers in CI; document key management. | Fewer SmartScreen warnings. | Release ADR |
| DIST-102 | macOS build, signing, and notarisation (if macOS is committed). | Platform parity. | Platform decision |
| DIST-103 | Auto-update with signature verification and staged rollout. | Users receive fixes. | Release ADR |

### 3.4 P2 — enabling work

- Provider acceptance checklist (API, terms, rate limits, attribution, failure mode, legal review).
- Threat model document (`docs/THREAT_MODEL.md`) covering the webview boundary, resolver, download paths, and update channel.
- Performance baseline and budgets (startup, idle RAM, installer size, search latency).
- `cargo audit` / `npm audit` policy and dependency review cadence.
- SBOM generation for releases.
- Localisation infrastructure and translator guide.
- Release checklist and rollback procedure.
- Documentation link checker and "docs updated" PR checklist.

---

## 4. Medium-term goals (0.3–0.6)

### M1 — 0.2 "Trustworthy downloads"

**Theme:** make the existing loop safe and predictable before expanding it.

Exit criteria:

- G0 complete; ADR-001…007 approved or rejected with reasons.
- P0 tasks complete.
- Risk labels are consistent across all providers and after resolution.
- Downloads use `.part` + atomic rename, a sane directory, a queue, and retries.
- CSP and URL validation are in place and tested.
- Resolution failures never produce an HTML file.
- CI enforces formatting, linting, tests, and a build.
- README matches the docs.
- Licence decided; `LICENSE` or an explicit proprietary notice is present.

### M2 — 0.3 "Durable workspace"

**Theme:** Lumen remembers what you were doing.

Requires a new persistence ADR (SQLite vs JSON vs embedded KV) covering:

- download queue and task state across restarts,
- history (local, clearable, off/on policy),
- settings (download root, concurrency, provider toggles, language),
- crash recovery and migration strategy,
- secret storage for tokens/keys (OS keychain),
- data export/delete.

Exit criteria:

- Paused downloads survive restart and resume from the correct byte.
- History is local, clearable, and never synced.
- Settings persist and are validated.
- Migration from "no database" is explicit and tested.
- No secret is stored in plaintext.

### M3 — 0.4 "Provider breadth and quality"

**Theme:** more sources without more fragility.

Candidates (choose 2–3, each with a provider checklist): Flathub, Snapcraft, Chocolatey, PyPI, crates.io, Hugging Face, additional Internet Archive collections, distro package APIs.

Exit criteria:

- Each new provider has contract tests/fixtures, rate-limit handling, attribution, and a documented failure mode.
- Deduplication and provider health are in place.
- "Adding a provider" guide exists and is accurate.
- No provider is added by bypassing anti-bot protections or terms.

### M4 — 0.5 "Provenance and verification"

**Theme:** turn "no known warning" into "here is what we actually checked".

Requires a verification policy ADR.

Exit criteria:

- File hashes are shown and comparable with publisher checksums.
- Signatures are verified where the publisher provides them, with signer identity.
- Optional reputation lookup is opt-in, disclosed, and hash-first.
- Every risk label explains its basis; no generic "verified".
- Tests cover the matrix and verification states.

### M5 — 1.0

**Theme:** a release that can be recommended without caveats.

Exit criteria:

- Signed Linux and Windows artifacts; macOS if committed; checksums and SBOM published.
- Auto-update with signature verification.
- Accessibility and localisation baseline complete.
- Security review / threat model complete; no open P0.
- Licence, contribution, and security policies in place.
- Performance budgets met (baselined in M1).
- Provider interface stable enough to document.
- Documentation current: vision, roadmap, ADR index, user guide, release checklist.
- No known data-loss or trust-overclaim bugs.

### Torrent track — decision pending

Not a milestone until an ADR is approved. Options:

1. Keep discovery + magnet handoff (default for 1.0).
2. Add "Open in torrent client" via the OS magnet handler.
3. Embed a BitTorrent engine (requires legal, security, sandbox, seeding, bandwidth, and disk review).
4. Remove the torrent provider to keep the product's promise narrow.

If option 3 is ever chosen, the ADR must define: no silent seeding, explicit per-download consent, bandwidth/disk limits, kill switch, test plan, and legal posture.

### Plugin track — after 1.0

Built-in providers only until a sandboxed plugin model exists. A plugin ADR must cover capabilities, signing, isolation (for example WASM or a restricted sidecar), update trust, and revocation. No arbitrary native code in the main process.

---

## 5. Long-term goals (1.x+)

- **Local-first discovery layer.** One place to search public sources with provenance, without a mandatory backend.
- **Extensible provider ecosystem.** A documented, sandboxed way for the community to add sources.
- **Provenance-first trust.** Verification is specific and auditable; labels never outrun evidence.
- **Cross-platform parity.** Linux, Windows, and macOS with the same core behaviour.
- **Power-user workflows.** Saved searches, presets, exportable settings, maybe a headless mode — only if they do not compromise the product's simplicity.
- **Community sustainability.** A licence and governance model that lets contributors participate and the project survive its maintainer.
- **Optional advanced acquisition.** Only with explicit ADRs and legal/safety review.

Long-term success is not "more features". It is: **users trust the result, understand the source, and keep the app installed.**

---

## 6. Decision gates (ADR queue)

The canonical list lives in [adr/INDEX.md](adr/INDEX.md). Summary:

| Decision | Needed before | Why it blocks work |
|---|---|---|
| Licence and open-source strategy (ADR-007) | Distribution, contributions, 1.0 | Without a licence, the project cannot honestly call itself open source or accept contributions safely. |
| Persistence store (SQLite vs JSON vs KV) | M2 | Queue, history, settings, and crash recovery all depend on it. |
| Secret storage (tokens, API keys) | SRCH-104 / VER-103 | Plaintext secrets are unacceptable. |
| BitTorrent scope and engine | Any torrent work | Legal, security, and UX consequences; default is handoff. |
| Verification policy (hashes, signatures, reputation uploads) | M4 | Privacy and trust claims depend on it. |
| Release signing and auto-update | 1.0 | Key management and update integrity are architectural. |
| Provider/plugin model and sandbox | Third-party providers | Unsandboxed plugins would break the security model. |
| Backend or telemetry (only if proposed) | Any such feature | Default is none; a proposal must justify the principle change. |
| Content policy and takedown process | 1.0 | Determines provider choices and legal exposure. |
| Platform support matrix | 1.0 | CI, signing, WebView baseline, and support promises. |

---

## 7. Sequencing and dependencies

```
Documentation gate (G0)
   ├─ approve vision/roadmap/ADRs
   ├─ decide licence (ADR-007)
   └─ answer open questions
          │
          ▼
M1 (0.2) Trustworthy downloads
   ├─ trust copy + risk matrix
   ├─ download lifecycle (.part, atomic, queue, retries)
   ├─ security hardening (CSP, URL validation, path confinement)
   └─ tests + CI gates
          │
          ▼
M2 (0.3) Durable workspace
   ├─ persistence ADR
   ├─ queue/history/settings
   └─ secret storage
          │
          ▼
M3 (0.4) Provider breadth ──► M4 (0.5) Provenance & verification
          │                              │
          └──────────────┬───────────────┘
                         ▼
                    M5 (1.0) Release readiness
```

Why this order:

- **Trust before features.** Adding providers on top of overclaiming labels multiplies the harm.
- **Security before persistence.** Storing history and tokens increases the value of a compromised webview.
- **Persistence before breadth.** More providers and a queue are painful without durable state.
- **Verification before 1.0.** A downloader that cannot show a hash is not ready to be recommended.
- **Licence before community.** Contributions without terms are a liability.

---

## 8. Health metrics (local and CI only)

No telemetry. These are measured on developer machines, in CI, or through opt-in usability sessions.

| Category | Metric | Target |
|---|---|---|
| Build | Installer size per platform | Baseline in M1, then no unexplained increase |
| Runtime | Startup to interactive; idle RSS | Baseline in M1; budgets set from data |
| Search | Per-provider p50/p95 latency; time to first/complete result | p95 bounded by per-provider timeout; partial results always shown |
| Download | Completion rate in integration tests; resume success | 100% of deterministic test cases |
| Quality | Tests for pure modules; clippy warnings; audit findings | Tests present; 0 warnings; no unreviewed high-severity advisories |
| Docs | ADR index freshness; broken links; README/doc consistency | Current; no broken links; no contradictions |
| Release | CI green; checksums; signing status | Required for every tag |

---

## 9. Risks and mitigations

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Provider API/HTML changes | High | Medium | Fixtures, contract tests, provider status, official APIs, fast adapter updates |
| Rate limits (GitHub 60/h) | High | Medium | Optional token, caching, backoff, per-provider budgets |
| Terms-of-service / legal challenge (scraping, torrent index) | Medium | High | Provider checklist, legal review, official APIs, content policy, no hosting/seeding |
| Malware delivered through a result | Medium | High | Honest labels, no auto-open, hashes, opt-in reputation, user confirmation |
| SSRF / local file access via malicious URLs | Medium | High | URL validation, private-network block, allowlists, CSP, capability audit |
| WebView inconsistencies | Medium | Medium | Test matrix, conservative UI, pinned versions, platform smoke tests |
| Signing key compromise / cost | Low | High | Documented key management, least privilege, rotation plan |
| Maintainer bus factor | Medium | High | ADRs, tests, docs, release automation, contributor guide |
| Scope creep | High | Medium | Vision non-goals, ADR gate, roadmap review |
| Trust erosion from overclaiming | Medium | High | Copy audit, "no known warnings" language, verification evidence |
| Documentation drift | High | Medium | Docs in PR checklist, index updates, link checks |
| Dependency supply chain | Medium | High | Lockfiles, audits, minimal dependencies, SBOM, review |

---

## 10. What we will not do

These are roadmap-level non-goals, derived from the [vision](PROJECT_VISION.md):

- No central crawler, index, or mandatory backend.
- No accounts, cloud sync, or cross-device history.
- No ads, telemetry, paid ranking, or data sale.
- No content hosting, mirroring, or seeding.
- No general-purpose browser.
- No media library or player as a core product.
- No package installation or dependency management.
- No antivirus or "100% safe" claims.
- No DRM circumvention or paywall bypass.
- No auto-execution of downloaded files.
- No mobile app before 1.0.
- No third-party plugins before a sandbox model exists.
- No feature whose main purpose is to increase engagement.

---

## 11. How this roadmap changes

- The owner approves priorities; contributors propose.
- A change to direction, principles, or a decision gate requires an update here and, where architectural, an ADR.
- Completed items move to the changelog with a release reference.
- Estimates are refined only when work starts.
- If reality diverges from the roadmap, the roadmap is corrected — not the history.

### Change log

| Date | Version | Change |
|---|---|---|
| 2026-11-25 | 0.2-draft | Initial roadmap based on v0.1.1, the vision draft, and the first ADRs. Pending owner approval. |
