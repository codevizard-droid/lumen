# Architecture Decision Records — Index

| | |
|---|---|
| **Status** | Living index — 9 approved, 3 proposed, 4 superseded |
| **Last updated** | 2026-12-22 |
| **Owner** | Lumen project owner |
| **Next available number** | `ADR-017` |
| **Companion documents** | [PROJECT_VISION.md](../PROJECT_VISION.md), [ROADMAP.md](../ROADMAP.md) |

> An ADR is the project's memory. It records **why** an important architectural
> choice was made, what else was considered, and what it costs. It is not a
> feature spec, a tutorial, or a changelog.

---

## 1. Status model

| Status | Meaning | Binding? |
|---|---|---|
| **PROPOSED** | Drafted for review. For retrospective records, the decision already exists in code, but the written record has not been approved by the owner. | No |
| **APPROVED** | Explicitly approved by the project owner. Implementation may proceed subject to the roadmap. | Yes |
| **REJECTED** | Considered and not adopted. Kept for history with the reason. | No |
| **SUPERSEDED** | Replaced by a newer ADR. The replacement is linked. | No (the successor is) |
| **DEPRECATED** | No longer relevant; no replacement. | No |

**Approval is explicit.** A merged pull request, a shipped feature, or an agent's
agreement does not approve an ADR. The owner must say `APPROVED` (or the
equivalent in writing). ADR-004…005 remain **PROPOSED** even though parts of
their decisions already exist in code: the records still need sign-off.
ADR-001 was superseded by the approved ADR-015 on 2026-12-20; the Slint
migration completed in v0.1.7 (2026-12-21), and the Tauri/React code was removed. ADR-008 was
approved with the owner's 2026-11-26 task instruction to
remove web pages and implement file-first results. On 2026-12-16 the owner
approved ADR-009…014 (persistence, embedded BitTorrent, AGPL-3.0-or-later,
Minisign auto-update, platform-specific driver sources, privileged driver
install), superseding ADR-003, ADR-006 and ADR-007.

### Record types

- **Retrospective** — documents a decision already embodied in the codebase.
- **Prospective** — proposes a decision that has not been implemented.

---

## 2. ADR workflow

When a new idea appears:

1. **Do not create the final ADR and do not write code.**
2. Analyse the idea against the [vision](../PROJECT_VISION.md), the [roadmap](../ROADMAP.md), and existing ADRs.
3. Draft a **PROPOSED** ADR containing: Context, Goals, Options, Decision, Rationale, Consequences, Risks.
4. Show the owner the draft (in chat or as a `PROPOSED` file).
5. The owner may correct, extend, or reject it.
6. Only after the owner says **APPROVED**:
   - change the status to `APPROVED`,
   - set the approval date,
   - update this index,
   - begin implementation (if the roadmap allows it).
7. If rejected, mark it `REJECTED` and record why. Do not delete it.

### Approval message format

The owner can approve one ADR or a batch:

```
APPROVED ADR-001
APPROVED ADR-001..ADR-006
APPROVED ADR-007 option A
REJECTED ADR-007 — reason...
```

For ADR-007 (licence), approval must also name the option.

### Changing an approved ADR

Do not rewrite history. Create a new ADR that **supersedes** the old one. Update
both files:

- old: `Status: SUPERSEDED`, `Superseded by: ADR-XXX`;
- new: `Supersedes: ADR-YYY`.

Typos, formatting, and link fixes may be edited in place without a new ADR.

---

## 3. What requires an ADR

Create an ADR when a decision:

- changes the runtime, framework, or core language;
- changes data ownership, persistence, or the privacy model;
- changes the trust/safety model or a security boundary;
- changes distribution, licensing, signing, or auto-update;
- changes the provider/plugin model or adds a new execution surface;
- adds or removes a backend, account system, or telemetry;
- is expensive to reverse;
- constrains future choices in a way a future contributor must know about.

**No ADR needed** for: colours, copy, icons, layout tweaks, small refactors,
test organisation, dependency patch bumps, bug fixes that do not change a
decision, file names, or local tooling.

When in doubt, ask the owner. A short ADR is cheaper than an undocumented
irreversible choice.

---

## 4. Index

| ID | Title | Status | Type | Date | Related |
|---|---|---|---|---|---|
| [ADR-001](ADR-001-tauri-over-electron.md) | Desktop stack: Tauri 2 + Rust over Electron | SUPERSEDED (→ 015) | Retrospective | 2026-11-25 | 008, 010, 015 |
| [ADR-003](ADR-003-no-persistence-in-v0.1.md) | No persistence layer in v0.1 (SQLite/JSON deferred) | SUPERSEDED (→ 009) | Retrospective | 2026-11-25 | 006 |
| [ADR-004](ADR-004-advisory-risk-labels.md) | Advisory risk labels, never verification claims | PROPOSED | Retrospective | 2026-11-25 | 005, 008, 013 |
| [ADR-005](ADR-005-federated-providers.md) | Federated providers with local ranking | PROPOSED | Retrospective | 2026-11-25 | 001, 004, 008 |
| [ADR-006](ADR-006-http-only-downloads.md) | HTTP-only download engine; torrents deferred | SUPERSEDED (→ 010) | Retrospective | 2026-11-25 | 003, 004, 005, 008 |
| [ADR-007](ADR-007-open-source-strategy.md) | Open-source strategy and licence | SUPERSEDED (→ 011) | Prospective | 2026-11-25 | — |
| [ADR-008](ADR-008-file-first-trust-levels.md) | File-first search, grouped tiles, and source trust levels | APPROVED | Prospective | 2026-11-26 | 001, 004, 005, 013 |
| [ADR-009](ADR-009-sqlite-persistence.md) | SQLite persistence for history, settings, downloads, and torrents | APPROVED | Retrospective | 2026-12-16 | 003, 010, 014 |
| [ADR-010](ADR-010-embedded-bittorrent.md) | Embedded BitTorrent engine (`librqbit`) alongside HTTP downloads | APPROVED | Retrospective | 2026-12-16 | 006, 008, 009 |
| [ADR-011](ADR-011-license-agpl.md) | Licence — GNU AGPL-3.0-or-later | APPROVED | Retrospective | 2026-12-16 | 007 |
| [ADR-012](ADR-012-minisign-auto-update.md) | Auto-update via Minisign signatures and `latest.json` (native updater since v0.1.7) | APPROVED | Retrospective | 2026-12-16 | 010, 015 |
| [ADR-013](ADR-013-linux-driver-source.md) | Platform-specific driver sources; Linux uses distribution packages | APPROVED | Retrospective | 2026-12-16 | 004, 008, 014 |
| [ADR-014](ADR-014-privileged-driver-install.md) | Privileged driver installation from the driver centre | APPROVED | Retrospective | 2026-12-16 | 009, 013 |
| [ADR-015](ADR-015-native-rust-gui.md) | Native Rust GUI toolkit: replace Tauri WebView/React with Slint | APPROVED | Prospective | 2026-12-20 | 001, 011, 012 |
| [ADR-016](ADR-016-privileged-software-updates.md) | Privileged software updates from the app (password per operation, never stored) | APPROVED | Prospective | 2026-12-22 | 012, 014 |

**Summary:** 9 approved, 3 proposed, 0 rejected, 4 superseded. ADR-002 (browser
handoff for web pages) was removed by owner decision on 2026-11-26.

---

## 5. Decision map

Use this map to find the relevant record before proposing a change.

| Domain | Decision | ADR |
|---|---|---|
| Desktop runtime | Native Rust + Slint GUI (v0.1.7); Tauri 2 + React superseded, no WebView/Electron | 001, 015 |
| Page vs file | File-first only; no browser handoff; Web contributes direct files only | 008 |
| Persistence | SQLite via SQLx (`db.rs`, migrations) stores history, settings, download tasks, torrent tasks, AV cache; startup restore | 009 (supersedes 003) |
| Trust | Advisory `safe` / `caution` / `danger`; source trust `Official` / `Verified` / `Community` | 004, 008 |
| Search | Pluggable providers, live fan-out, per-provider timeout, local lexical ranking, grouped file tiles | 005, 008 |
| Downloads | HTTP(S) streaming with `.part` resume, queue/retry, plus embedded BitTorrent via `librqbit` (`torrent.rs`); Windows MSI removed | 010 (supersedes 006) |
| Licensing | GNU AGPL-3.0-or-later (`LICENSE`, `NOTICE`, `Cargo.toml`) | 011 (supersedes 007) |
| Auto-update | Native `lumen-core::updater` + Minisign signatures, `latest.json` (same key/format as 0.1.6); private repo gives 404 until public or mirrored | 012 |
| Software updates | Package-manager updates run in-app; sudo password asked per operation and never stored | 016 |
| Drivers | Platform-specific sources: Microsoft Update Catalog on Windows; distribution packages on Linux; confirmed privileged install on Linux | 013, 014 |

---

## 6. Compliance notes (documented gaps)

These are places where the v0.1.x implementation does **not** yet match a
decision or a principle. They are recorded here so the documentation does not
lie. They are **not** permission to start coding before the documentation gate.

| Gap | Evidence | Conflicts with | Tracked by |
|---|---|---|---|
| Provisional search risk is heuristic; final risk is computed on resolve, but the `danger` check is only in the UI (`crates/lumen-app/src/main.rs`) and `start_download`/`torrent_start` do not enforce it in the backend | `search/*`, `resolver.rs`, `crates/lumen-app/src/main.rs`, `lib.rs` | ADR-004 | TRUST-102 |
| Provider risk/trust heuristics remain coarse: Archive.org and Web hardcode `safe`, GitHub marks third-party repos `Official`, and torrent search always uses `caution` | `search/archive.rs`, `search/web.rs`, `search/github.rs`, `search/torrent.rs` | ADR-004, ADR-008 | TRUST-102 |
| `category` is still sent as `null` to the backend; category pills filter results client-side in the Slint app | `crates/lumen-app/src/main.rs`, `crates/lumen-core/src/search/mod.rs` | ADR-005 | SRCH-102 |
| Provider errors/timeouts are collected in `ProviderStatus` but not shown by the UI; one slow provider still delays the whole search up to the 8 s per-provider timeout | `search/mod.rs`, `crates/lumen-app/src/main.rs` | ADR-005 | SRCH-101 |
| Resolver/downloader accept arbitrary URLs from search results; no allowlist or private-network block; `saveDir` is not confined to the downloads root | `resolver.rs`, `downloader.rs`, `db.rs`, `crates/lumen-app/src/main.rs` | ADR-006, ADR-008, vision P4/P9 | SEC-102, SEC-104 |
| Archive/GitHub resolution can fall back to an item/repository page, and non-Web sources download the result without checking that it is a file | `resolver.rs` returns the original URL on failure; `crates/lumen-app/src/main.rs` downloads it | ADR-008 | RES-101 |
| There is no disk-space check or bandwidth limit | `downloader.rs` | vision P3 | DL-104, DL-105 |
| Ranking still has no dedicated unit tests; many provider tests are live-only (`#[ignore]`) | `ranking.rs`, `search/*` | ADR-004, ADR-005 | QUAL-101 |
| README duplicates the roadmap summary; keep it synchronized with `docs/ROADMAP.md` | `README.md` | vision P2 | DOC-101 |

---

## 7. Decision queue (not yet numbered)

The next ADR number is `ADR-017`. These topics need an ADR, but only when the
roadmap reaches them. Do not reserve numbers in advance.

| Topic | Needed before | Notes |
|---|---|---|
| Windows driver installation | implementing UAC + `pnputil`/`expand` flow | ADR-014 defers Windows; requires its own execution-surface and confirmation record. |
| Verification policy | M4 | Hashes, signatures, reputation lookups, upload consent, wording. |
| Public update mirror / key rotation | if the repo stays private or keys change | ADR-012 documents the private-repo 404 constraint and key handling. |
| Provider/plugin model | Third-party providers | Sandbox, capabilities, signing, revocation. |
| Backend or telemetry | Only if proposed | Default: none. A proposal must justify changing a principle. |
| Content policy and takedown | 1.0 | Torrent sources, illegal content, provider removal. |
| Platform support matrix | 1.0 | Minimum OS/WebView versions, macOS commitment. |

---

## 8. Session start rule

Before starting any task, read in this order:

1. [`PROJECT_VISION.md`](../PROJECT_VISION.md)
2. [`ROADMAP.md`](../ROADMAP.md)
3. This index
4. Every ADR listed above

Then:

- check whether the task conflicts with the vision or an ADR;
- if it does, **stop and report the conflict** before writing code;
- if it requires a new important decision, propose a `PROPOSED` ADR first;
- state any assumptions that are not covered by the documents.

The documents are the source of truth. Conversation context is not.

---

## 9. ADR template

Copy this into `docs/adr/ADR-XXX-short-slug.md`.

```markdown
# ADR-XXX: Title

Status: PROPOSED
Date: YYYY-MM-DD
Record type: Prospective | Retrospective
Supersedes: ADR-YYY (optional)
Superseded by: ADR-ZZZ (only when superseded)

## Context

What is the problem? What constraints, forces, and existing decisions matter?
Include the evidence: code, user need, legal constraint, operational reality.

## Goals

What must this decision achieve? What must it not break?

## Options Considered

### Option A — Name

**Advantages**

- ...

**Disadvantages**

- ...

### Option B — Name

**Advantages**

- ...

**Disadvantages**

- ...

## Decision

The chosen option, stated precisely. Include scope and explicit non-goals.

## Rationale

Why this option wins against the others, given the goals and constraints.

## Consequences

### Positive

- ...

### Negative

- ...

### Risks

- ...

## Related ADRs

- ADR-XXX — ...
```
