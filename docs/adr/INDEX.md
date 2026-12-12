# Architecture Decision Records — Index

| | |
|---|---|
| **Status** | Draft — awaiting owner approval |
| **Last updated** | 2026-11-26 |
| **Owner** | Lumen project owner |
| **Next available number** | `ADR-009` |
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
equivalent in writing). This is why ADR-001 and ADR-003…007 are marked
**PROPOSED** even though they describe code already shipped: the decision exists,
but the record still needs sign-off. ADR-008 was approved with the owner's
2026-11-26 task instruction to remove web pages and implement file-first
results.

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
| [ADR-001](ADR-001-tauri-over-electron.md) | Desktop stack: Tauri 2 + Rust over Electron | PROPOSED | Retrospective | 2026-11-25 | 008, 006 |
| [ADR-003](ADR-003-no-persistence-in-v0.1.md) | No persistence layer in v0.1 (SQLite/JSON deferred) | PROPOSED | Retrospective | 2026-11-25 | 006 |
| [ADR-004](ADR-004-advisory-risk-labels.md) | Advisory risk labels, never verification claims | PROPOSED | Retrospective | 2026-11-25 | 005, 006, 008 |
| [ADR-005](ADR-005-federated-providers.md) | Federated providers with local ranking | PROPOSED | Retrospective | 2026-11-25 | 001, 004, 008 |
| [ADR-006](ADR-006-http-only-downloads.md) | HTTP-only download engine; torrents deferred | PROPOSED | Retrospective | 2026-11-25 | 003, 004, 005, 008 |
| [ADR-007](ADR-007-open-source-strategy.md) | Open-source strategy and licence | PROPOSED | Prospective | 2026-11-25 | — |
| [ADR-008](ADR-008-file-first-trust-levels.md) | File-first search, grouped tiles, and source trust levels | APPROVED | Prospective | 2026-11-26 | 001, 004, 005, 006 |

**Summary:** 1 approved, 6 proposed, 0 rejected, 0 superseded. ADR-002 (browser
handoff for web pages) was removed by owner decision on 2026-11-26.

---

## 5. Decision map

Use this map to find the relevant record before proposing a change.

| Domain | Decision | ADR |
|---|---|---|
| Desktop runtime | Tauri 2 + Rust + React; no Electron | 001 |
| Page vs file | File-first only; no browser handoff; Web contributes direct files only | 008 |
| Persistence | In-memory only in v0.1; durable store requires a new ADR | 003 |
| Trust | Advisory `safe` / `caution` / `danger`; source trust `Official` / `Verified` / `Community` | 004, 008 |
| Search | Pluggable providers, live fan-out, local lexical ranking, grouped file tiles | 005, 008 |
| Downloads | HTTP(S) only, streaming, resume; no embedded BitTorrent | 006 |
| Licensing | Not decided; Apache-2.0 proposed | 007 |

---

## 6. Compliance notes (documented gaps)

These are places where the v0.1.x implementation does **not** yet match a
decision or a principle. They are recorded here so the documentation does not
lie. They are **not** permission to start coding before the documentation gate.

| Gap | Evidence | Conflicts with | Tracked by |
|---|---|---|---|
| Risk is evaluated before the concrete asset is resolved | `search/github.rs` uses repo name/URL; `resolver.rs` chooses the asset later | ADR-004 | TRUST-102 |
| Torrent executables are only `caution`; Archive is hardcoded `safe`; Web direct files use a URL heuristic | `search/torrent.rs`, `search/archive.rs`, `security.rs` | ADR-004 | TRUST-102 |
| GitHub search results are classified `Official` even when the repository is a third-party re-upload | `search/github.rs` | ADR-008 | TRUST-103 |
| `category` is sent as `null` and ignored by the backend; filtering is client-side | `src/App.tsx`, `src-tauri/src/search/mod.rs` | ADR-005 | SRCH-102 |
| One slow provider can stall the whole search; provider errors disappear into stderr | `search/mod.rs` (`join_all`, 20 s client timeout) | ADR-005, vision P5 | SRCH-101 |
| Resolver/downloader accept arbitrary URLs from the webview; no allowlist or private-network block | `lib.rs`, `resolver.rs`, `downloader.rs` | ADR-008, vision P4/P9 | SEC-102 |
| `saveDir` is not confined to a downloads root | `downloader.rs` | ADR-006, vision P3 | SEC-104 |
| Archive/GitHub resolution can fall back to an item/repository page, and non-Web sources download the result without checking that it is a file | `resolver.rs` returns the original URL on failure; `App.tsx` downloads it | ADR-008 | RES-101 |
| CSP is disabled | `tauri.conf.json` → `"csp": null` | ADR-001, security boundary | SEC-101 |
| Append-only downloads; no `.part`, atomic rename, or collision policy | `downloader.rs` | ADR-006 | DL-102 |
| Cancel deletes the partial file without confirmation | `downloader.rs` | ADR-006, vision P3 | DL-103 |
| No queue, retry, disk-space check, or bandwidth limit | `downloader.rs` | ADR-006 | DL-104, DL-105 |
| Tests cover the portable download directory, grouping heuristics, URL validation, and live smoke paths; ranking, risk, and resolver resolution have no unit tests | `src-tauri/src/downloader.rs`, `src-tauri/src/search/mod.rs`, `src-tauri/src/resolver.rs` | ADR-004, ADR-005, ADR-008 | QUAL-101 |
| Public repository has no licence | repository root | ADR-007, vision P8 | DOC-102 |
| README's tagline and feature list can imply torrent downloads; its roadmap duplicates the docs | `README.md` | ADR-006, vision P2 | DOC-101 |

---

## 7. Decision queue (not yet numbered)

The next ADR number is `ADR-009`. These topics need an ADR, but only when the
roadmap reaches them. Do not reserve numbers in advance.

| Topic | Needed before | Notes |
|---|---|---|
| Persistence store | M2 (queue/history/settings) | Compare SQLite, JSON with atomic writes, embedded KV. Include crash recovery, migrations, privacy, and export/delete. |
| Secret storage | GitHub token / VirusTotal key | Prefer OS keychain; no plaintext in config files. |
| BitTorrent scope and engine | Any torrent work | Default is magnet copy only. If embedded: legal review, no silent seeding, sandbox, limits. |
| Verification policy | M4 | Hashes, signatures, reputation lookups, upload consent, wording. |
| Release signing and auto-update | 1.0 | Key management, update integrity, rollback. |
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
