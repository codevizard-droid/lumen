# Lumen — Project Vision

| | |
|---|---|
| **Status** | Draft v1.0 — awaiting owner approval |
| **Last updated** | 2026-11-25 |
| **Owner** | Lumen project owner |
| **Scope** | Product purpose, direction, principles, boundaries |
| **Change cadence** | Rare |
| **Companion documents** | [ROADMAP.md](ROADMAP.md), [adr/INDEX.md](adr/INDEX.md) |

> This document explains **why Lumen exists** and **what it should become**.
> It does not describe implementation details, schedules, or individual features.
> Those belong in the [roadmap](ROADMAP.md) and in [ADRs](adr/INDEX.md).

---

## 1. In one sentence

**Lumen is a fast, local-first desktop client that searches many public sources at once, shows where every result really comes from, and downloads the file you meant — without the browser-tab scavenger hunt.**

---

## 2. The short version

- **One query, many public sources.** Lumen queries sources live; it does not crawl or index the web itself.
- **Provenance is visible.** Every result is attributed to the source that returned it.
- **The file is the goal.** Lumen resolves pages to downloadable artifacts where it safely can, and hands the rest to the user's browser.
- **Local-first by default.** No account, no central index, no telemetry.
- **Honest safety.** Risk labels are advisory heuristics, never a promise that a file is malware-free.

---

## 3. What Lumen is

Lumen is a **desktop meta-search and download client for publicly accessible files and media**.

It sits between the user and sources such as:

- GitHub repositories and release assets,
- Internet Archive items,
- public BitTorrent indexes (magnet links in v0.1),
- general web search results.

Lumen normalises heterogeneous results into one model, ranks them locally for the current query, displays their origin and a risk signal, and — where a safe, direct artifact can be identified — downloads it inside the app with progress, pause, resume, and cancel.

Lumen is a **client**, not a platform:

- it does not host content,
- it does not operate a crawler or a central search index,
- it does not require an account or a backend,
- the source remains the source.

Lumen is deliberately a **desktop application**. It needs local filesystem access, long-running downloads, and a clear security boundary between the network and the user's disk. A web page cannot provide that honestly.

**Current reality (v0.1.1, 2026-11-22):** Lumen proves the core loop — federated search, local ranking, asset resolution for GitHub and Archive.org, and direct HTTP downloads on Linux and Windows. It is a credible first release, not yet a dependable daily driver.

---

## 4. What Lumen is not

Lumen is **not**:

- **a search engine or web crawler** — it has no index of its own and never pretends to have one;
- **a content host, mirror, or CDN** — there are no Lumen servers storing files;
- **a general-purpose web browser** — human-facing web pages are handed to the system browser;
- **a BitTorrent client (v0.1)** — magnet links can be discovered and copied, not downloaded;
- **a browser download manager** — it does not capture or accelerate arbitrary browser traffic;
- **an antivirus, signature verifier, or reputation service** — risk labels are heuristics, not scans;
- **a package manager** — it may surface packages, but it does not install, upgrade, or resolve dependencies;
- **a media library or player** — previews may come later; a library is not the product;
- **a store, marketplace, or recommendation feed** — there is no paid ranking, advertising, or engagement loop;
- **an account/cloud-sync product** — local state stays local;
- **a piracy tool** — it does not host, seed, mirror, or circumvent DRM/paywalls, and it does not maintain a private index of infringing content;
- **a mobile-first product** — the problems it solves are desktop problems.

If a proposed feature only makes sense by violating one of these boundaries, it is not a Lumen feature; it is a different product.

---

## 5. Why Lumen exists

The open web is excellent at **publishing** files and terrible at helping someone **find the right one safely**.

Today the path from intent to file usually looks like this:

1. Search the web.
2. Open several landing pages.
3. Distinguish the real download button from the advertisements.
4. Find the release asset for the right OS and architecture.
5. Download it in a browser that offers weak progress, resume, and provenance.
6. Guess whether the file is official, outdated, or dangerous.

That path costs three things:

- **Time** — tabs, re-searches, and page navigation.
- **Trust** — unofficial builds, renamed installers, fake download buttons.
- **Control** — downloads that cannot be paused cleanly, resumed, or attributed.

Existing tools each solve only one part:

- search engines find pages, not artifacts;
- download managers download, but do not search;
- package managers only cover curated repositories;
- torrent clients only cover torrents.

**Lumen unifies discovery and acquisition while staying a client.**

### Product thesis

1. **Search and download are one workflow, not two.**
2. **Provenance is part of the file.** A download without a source is an orphan.
3. **Local-first is a feature, not a limitation.** No account is a feature. No telemetry is a feature.
4. **Safety is information plus friction, not gatekeeping.** Show the risk, explain it, let the user decide — but never pretend to guarantee safety.
5. **Small tools should be inspectable and composable.** A provider should be addable without rewriting the product.

---

## 6. Who Lumen is for

### Primary users

1. **Open-source software scouts (Linux and Windows).**
   They know what they want, but not which repository, release tag, or asset name contains it. They want the actual release, not a landing page.

2. **Archive researchers and collectors.**
   They search the Internet Archive for public-domain video, audio, texts, and software, and want the file — not the viewer.

3. **Privacy-conscious power users.**
   They refuse accounts, ads, cloud sync, and engagement feeds. They understand magnets, checksums, and package formats.

### Secondary users

- developers evaluating tools and libraries;
- educators and students looking for open courseware and media;
- maintainers and small teams distributing builds;
- users on constrained hardware who need a small, fast app.

### Who Lumen is not for

- users who want a curated streaming catalogue or a store;
- users looking primarily for infringing content;
- enterprise fleet or package management;
- casual mobile users;
- people who expect a browser replacement.

Lumen optimises for **intent**, not for browsing or endless discovery.

---

## 7. Product vision

### 7.1 Vision statement

> **Make finding and getting a public file as direct and trustworthy as opening a local one.**

### 7.2 Three horizons

| Horizon | What it means | What success looks like |
|---|---|---|
| **H1 — Now (0.1.x)** | Prove the core loop: federated search → local ranking → safe resolution → direct download → resume. | A user can search four sources, understand each result, and download a direct file with visible progress. |
| **H2 — Next (0.x–1.0)** | Become a dependable download workspace: persistence, queue, history, settings, verification, broader providers, signed and updateable builds, macOS, accessibility, localisation. | Lumen is the app a technical user keeps installed and reaches for by default. |
| **H3 — Long term (1.x+)** | Become a local-first discovery layer for the open web: an extensible, sandboxed provider ecosystem, strong provenance, optional advanced acquisition, community-maintained sources — with no mandatory backend. | The desktop front door to public files, owned by the user rather than by an index. |

### 7.3 North star

> **A user can go from a vague intent to the right file, understand where it came from and what could go wrong, and have it on disk — without leaving Lumen, creating an account, or being deceived.**

This is a qualitative north star. It is validated through local benchmarks, CI, usability tests, and opt-in feedback — **never** through surveillance.

---

## 8. Global principles

These principles are non-negotiable. A feature that cannot satisfy them is not a Lumen feature.

### P1. Local-first and private by default

**In practice:** no account, no mandatory backend, no telemetry, no analytics, no ads, no query history unless the user explicitly enables it. Queries go directly from the user's device to the selected sources.

**Red line:** silent collection, phone-home behaviour, or a feature that only works by uploading the user's library or history.

### P2. Provenance is a first-class feature

**In practice:** every result displays its source; resolution steps are explainable; the final artifact can be traced to a provider, an API call, and a resolver decision. "Where did this come from?" must always have an answer.

**Red line:** presenting aggregated results as if Lumen itself vetted or hosted them.

### P3. The user decides

**In practice:** no silent downloads, no automatic execution, no background installs. Destructive actions (cancel and delete, overwrite, execute) require clear intent. Friction is applied where the consequences are irreversible.

**Red line:** auto-running a downloaded file or hiding a destructive default behind a single click.

### P4. Honest safety, never authority theatre

**In practice:** risk labels describe **known warnings**, not a guarantee. "Verified" is only used when something was actually verified, by whom, and how. Dangerous results require explicit confirmation. The UI explains why a label was applied.

**Red line:** calling a file "safe", "verified", or "virus-free" without evidence; using a green shield to imply an audit that never happened.

### P5. Federated, resilient, source-respecting

**In practice:** providers are pluggable; one failing provider does not take down the search; official APIs are preferred; rate limits and terms are respected; scraping is a last resort with review. Partial results are better than a stalled screen.

**Red line:** building a central index, bypassing anti-bot protections, or hammering a source without backoff.

### P6. Small, fast, native-feeling

**In practice:** the app starts quickly, idles cheaply, and feels like a desktop tool. The UI is calm and legible; motion is purposeful. Performance budgets are measured locally and in CI.

**Red line:** adding a runtime or service that multiplies footprint without a user-visible benefit.

### P7. Documentation before features; decisions are recorded

**In practice:** architecture-changing work starts with an ADR. The vision is stable; the roadmap is current; the ADR index is the memory of the project. A conflict between a new idea and the vision or an accepted ADR is surfaced, not silently resolved.

**Red line:** merging an irreversible architectural choice because "it was faster" without a record.

### P8. Open to inspection

**In practice:** the source is publicly available, the build is reproducible enough to audit, and release artifacts are checksummed. The final licence and open-source strategy are decided in [ADR-007](adr/ADR-007-open-source-strategy.md); until that ADR is approved, no legal open-source guarantee is made.

**Red line:** claiming "open source" while no licence grants those rights.

### P9. Legal and ethical boundaries

**In practice:** Lumen does not host, mirror, seed, or recommend infringing content. It surfaces what public sources return, keeps source labels visible, and respects provider terms. Features that materially increase misuse risk (for example, an embedded BitTorrent client) require an explicit ADR with legal and safety review.

**Red line:** DRM circumvention, paywall bypass, seeding, or building a private index of copyrighted works.

---

## 9. Trust and safety stance

Lumen aggregates untrusted material. It cannot inspect every byte and must not pretend to.

The trust model is therefore:

1. **Source attribution** — show which provider returned the result and whether the publisher is identifiable.
2. **Advisory risk labels** — `safe` means "no known warning from current heuristics", not "malware-free".
3. **Proportional friction** — dangerous artifacts require an explicit confirmation; nothing is executed automatically.
4. **Verification only when real** — future checksums and signatures are displayed as "matches the publisher's checksum" or "signed by X", never as a generic "safe".
5. **No silent uploads** — reputation services (for example VirusTotal) are opt-in, disclosed, and preferably hash-only.
6. **Explainability** — the user can see why a label was applied.

**Known gap in v0.1.1:** the UI labels `safe` results as "Verified source" even though no verification occurs, and risk is assessed before a concrete release asset is resolved. [ADR-004](adr/ADR-004-advisory-risk-labels.md) records the intended policy; the implementation gap is tracked in the [roadmap](ROADMAP.md).

---

## 10. Privacy stance

- **No account.** There is nothing to sign in to.
- **No telemetry by default.** No analytics, crash pings, or usage beacons.
- **No central index.** Search queries are sent directly to the selected providers. The providers see what they would see from a browser request; this is inherent to federated search.
- **No query history by default.** v0.1.1 keeps download state in memory only. If history is added, it is local and can be cleared.
- **No ads, no paid ranking, no data sale.**
- **Future remote features are opt-in and off by default**, with a clear description of what leaves the device.

Privacy is not a mode. It is the default.

---

## 11. Success signals

Lumen is succeeding when:

### Product signals

- A user can explain **where a result came from** without leaving the app.
- A user finds the intended artifact in **one or two queries**, not a tab farm.
- Downloads **resume after a network drop** instead of restarting.
- A dangerous file always produces **friction and an explanation**.
- No risk label ever claims more assurance than the project can prove.
- A new provider can be added **without touching the UI**.

### Engineering signals (measured locally or in CI, never collected from users)

- Search shows **partial results** within a bounded time even when one provider is slow.
- Direct HTTP downloads complete reliably; resume works against a local test server.
- The app has **no silent network calls** beyond user-initiated search, resolve, and download.
- The test suite covers ranking, risk classification, URL validation, and download state transitions.
- CI enforces formatting, linting, tests, and dependency audits.
- Release artifacts are checksummed; signing and update verification are on the path to 1.0.

### Documentation signals

- Every important architectural choice has an ADR.
- The ADR index is current and every ADR has a clear status.
- The roadmap reflects reality, including known gaps.
- `README` does not contradict the vision or the ADRs.

Exact numeric targets (startup time, idle memory, search latency, installer size) are baselined in the roadmap's M1 milestone. They are **not** invented here.

---

## 12. Governance: how this document and decisions evolve

### 12.1 The hierarchy

1. **Project Vision** (this document) — why the project exists and what it will never do.
2. **Roadmap** — what is being worked on, in what order, and why.
3. **ADRs** — how important architectural decisions were made and what they cost.
4. **Code and tests** — the current implementation.

A lower layer may not silently contradict a higher one.

### 12.2 Changing the vision

The vision changes **rarely**. A change requires:

- an explicit proposal to the project owner;
- a written explanation of what changed and why;
- an update to this document's change log;
- an ADR if the change affects architecture, trust, distribution, or a stated principle.

### 12.3 ADR workflow

1. A new idea is **analysed**, not implemented.
2. If it is an important architectural decision, a **PROPOSED** ADR is drafted with context, goals, options, decision, rationale, consequences, and risks.
3. The owner reviews it and may correct, extend, or reject it.
4. Only after the owner says **APPROVED** does the ADR become binding and implementation begin.
5. Approved ADRs are not rewritten to hide history; they are **superseded** by a new ADR.

The canonical status definitions and template live in [adr/INDEX.md](adr/INDEX.md).

### 12.4 Session start rule

Before any task, an agent or contributor must read, in order:

1. `PROJECT_VISION.md`
2. `ROADMAP.md`
3. `adr/INDEX.md`
4. every ADR listed in the index

Then analyse the task. If the task conflicts with the vision or an ADR, **stop and report the conflict** before writing code.

### 12.5 Documentation-first gate (current)

The documentation baseline (this file, the roadmap, the ADR index, and the first ADRs) is **not yet approved**. Until the owner approves it:

- no new features are started;
- only documentation fixes, questions, and approval updates are in scope;
- the existing v0.1.1 implementation is treated as the baseline that the documents describe, not as permission to continue building.

### 12.6 Ownership

The project owner has the final say on vision, roadmap priority, ADR approval, licensing, and release. Contributors propose; the owner decides. Decisions are recorded so the reasoning survives the conversation.

---

## 13. Open questions for the owner

These are genuine ambiguities that affect the documents. The "working assumption" is what the current draft uses; it is not a decision until the owner confirms it.

| # | Question | Why it matters | Working assumption |
|---|---|---|---|
| Q1 | **Licence and open-source strategy?** | Without a licence, the public repository is not legally open source; contributions and distro packaging are blocked. | Apache-2.0 proposed in [ADR-007](adr/ADR-007-open-source-strategy.md); awaiting approval. |
| Q2 | **Is BitTorrent a destination or a handoff?** | An embedded client changes the product's risk, legal posture, size, and UX. | v0.1 is handoff-only (copy magnet); no embedded client before 1.0 without an ADR. |
| Q3 | **Which platforms are first-class?** | Signing, CI, WebView testing, and support load depend on it. | Linux and Windows are first-class; macOS is planned but not promised before 1.0. |
| Q4 | **How is the project sustained?** | Affects licence choice, community expectations, and whether paid features can exist. | No ads, no paid ranking, no data sale. Donations/support model undecided. |
| Q5 | **How deep should verification go?** | Checksums and signatures are useful; VirusTotal-style services add privacy and dependency questions. | Publisher-provided hashes/signatures where available; reputation services opt-in only. |
| Q6 | **Will there ever be a backend?** | A backend enables caching, rate-limit pooling, and metadata, but breaks the no-server principle. | No required backend. Any optional service is opt-in, documented, and off by default. |
| Q7 | **What is the content policy for torrent/web results?** | Determines legal exposure and provider choices. | Surface public APIs; no hosting/seeding; explicit policy before 1.0. |
| Q8 | **Built-in providers only, or a third-party plugin model?** | Plugins enable breadth but require a sandbox and a security model. | Built-in providers before 1.0; plugins only after a sandbox ADR. |
| Q9 | **Is the name "Lumen" final?** | The name is crowded; trademark risk grows with distribution. | Keep for now; review before 1.0. |
| Q10 | **Documentation language?** | Affects contributor reach and maintenance. | English, matching the repository; a Ukrainian translation can be added. |
| Q11 | **Documentation location?** | Docs must live with the code to be versioned and reviewed. | `lumen/docs/` in the repository (current draft). |
| Q12 | **What are the minimum supported OS/WebView versions?** | Determines CSS/JS baseline, CI images, and support policy. | To be set with the 1.0 support matrix. |

---

## 14. Change log

| Date | Version | Change |
|---|---|---|
| 2026-11-25 | 1.0-draft | Initial vision derived from the v0.1.0/v0.1.1 implementation, README, and owner's documentation rules. Pending owner approval. |

---

*This document is intentionally high-level. If a statement here needs a code-level explanation, it belongs in the roadmap or an ADR instead.*
