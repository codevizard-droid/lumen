# ADR-006: HTTP-only download engine; torrents deferred

Status: SUPERSEDED
Date: 2026-11-25
Record type: Retrospective (v0.1 scope) + prospective (future torrent decision gate)
Implemented in: v0.1.0 (2026-11-21)
Supersedes: —
Superseded by: [ADR-010](ADR-010-embedded-bittorrent.md)

## Context

Lumen is presented as a "search and download" app. Its search results include
direct files (GitHub release assets, Archive.org files, direct file links) and
torrent magnet links. HTML pages are not results (ADR-008).

Implementing a BitTorrent client is a project of its own:

- DHT, trackers, peer discovery, NAT traversal, encryption;
- piece selection, disk I/O, hashing, resume;
- seeding policy and bandwidth management;
- legal exposure and abuse risk;
- a much larger attack surface and binary size;
- platform-specific networking and sandboxing.

v0.1.0 implements an HTTP/HTTPS streaming downloader and rejects magnet links
with a clear message. The UI copies magnets instead. This ADR records the scope
decision and the conditions for revisiting it.

## Goals

- Deliver reliable direct downloads in v0.1.
- Support progress, pause, resume, and cancel.
- Keep the engine small, auditable, and testable.
- Avoid turning Lumen into a distributor or seeder.
- Keep the disk and network behaviour predictable.
- Leave a clean path to a future torrent decision without committing to it now.
- Be honest in the UI and README about what is and is not supported.

## Options Considered

### Option A — Embed a BitTorrent engine now

Candidates: libtorrent (C++), rqbit (Rust), or an external Transmission daemon.

**Advantages**

- Full in-app torrent download.
- Integrated progress and resume.
- Matches the "torrents" promise in the README.

**Disadvantages**

- Large implementation and testing effort.
- DHT/NAT/peer management is a security and reliability surface.
- Seeding raises legal and ethical questions.
- Adds a native dependency or a second process.
- Distracts from making HTTP downloads correct.
- Requires a legal and content policy before it is responsible to ship.

### Option B — HTTP engine + magnet handoff (chosen for v0.1)

**Advantages**

- Small, focused, and testable.
- No seeding, no DHT, no NAT.
- No new native dependency.
- Clear legal boundary: Lumen downloads only what the user explicitly selects
  from a direct HTTP(S) URL.
- Keeps the product honest: torrent results are discovery, not download.

**Disadvantages**

- Incomplete torrent UX; users need an external client.
- The "download" promise is narrower than the marketing suggests.
- Magnet links are a dead end inside the app.
- Future integration will require a new ADR and a migration.

### Option C — Delegate all downloads to the browser

**Advantages**

- Simplest possible engine: none.
- Browser handles progress, resume, and security.
- Fewer permissions and less filesystem code.

**Disadvantages**

- Loses in-app progress, provenance, and control.
- The browser becomes the download UI; Lumen is only a launcher.
- No custom queue, risk handling, or atomic file lifecycle.
- Contradicts the core product goal.

### Option D — HTTP engine + "open in torrent client" integration

**Advantages**

- Better torrent UX than copying a magnet.
- No embedded engine or seeding.
- Uses the OS handler and the user's chosen client.

**Disadvantages**

- Platform-specific handler detection.
- Another external dependency and security consideration.
- Still no in-app progress.
- Could be a good incremental step after v0.2.

## Decision

For v0.1.x and the 0.2 milestone, implement **HTTP/HTTPS downloads only**.

- Stream with `reqwest`, emit progress events roughly every 250 ms.
- Resume from the existing file length using a `Range` request.
- Pause cooperatively; resume restarts the stream from the current length.
- Cancel stops the stream and (currently) deletes the partial file.
- Reject magnet links in `start_download` and `resume_download` with a clear
  message; the UI copies the magnet instead.
- Do not add a BitTorrent dependency, DHT, or seeding.

A future BitTorrent decision requires a new ADR that covers:

- engine choice and licence;
- sandbox and network permissions;
- legal and content policy;
- no silent seeding, explicit per-download consent;
- bandwidth, disk, and connection limits;
- kill switch and cleanup;
- testing and support burden.

### Scope and non-goals

- No BitTorrent, DHT, magnet handling, or seeding in v0.1.
- No background downloads after the app exits (current state is in-memory).
- No browser download capture.
- No DRM or paywall circumvention.
- No automatic execution of downloaded files.

## Rationale

HTTP downloads are the core of the product and are tractable. BitTorrent is a
different product with a different risk profile. Shipping a half-working torrent
client would be worse than an honest handoff: it would increase legal exposure,
binary size, and support burden while distracting from the reliability problems
that matter now (atomic files, queue, resume across restarts, integrity).

The magnet handoff preserves discovery without pretending to be a torrent client.
It also keeps the project's ethical boundary clear: Lumen does not seed or
distribute content.

## Consequences

### Positive

- A small, auditable download engine.
- No seeding or DHT liability.
- Focus on HTTP correctness, resume, and integrity.
- No new native dependency or second process.
- Clear, honest scope that can be explained to users.

### Negative

- Torrent results cannot be downloaded in-app.
- The UI and README overpromise if they say "download torrents".
- Users need an external client for magnets.
- A future embedded client will be a larger change than if it had been designed
  in from the start.
- The torrent provider still consumes search quota and screen space for a
  non-actionable result.

### Risks

- **User confusion and trust loss.** A "Download" app that cannot download
  magnets feels broken. Mitigation: explicit "Copy magnet" action, a short
  explanation, and README copy that separates discovery from download.
- **Legal exposure from the torrent index** even without a client. Mitigation:
  content policy, source review, and the ability to remove the provider.
- **Engine lock-in.** The current task model assumes a single HTTP stream.
  Mitigation: keep the model protocol-agnostic enough for a future engine, but do
  not build abstractions without a second implementation.
- **Current correctness bugs become entrenched.** Append mode, filename
  collisions, cancel-deletes-file, and no queue are not acceptable long-term.
  Mitigation: DL-102…DL-105 in the roadmap.
- **Magnet handler security** if "open in client" is added. Mitigation: allowlist
  schemes, show the destination, and never auto-open.

### Revisit triggers

- A legal/content policy is approved and an engine ADR is accepted.
- Users consistently request in-app torrent downloads.
- A safe, sandboxed Rust engine (for example rqbit) can be integrated without
  seeding by default.
- The HTTP engine is stable enough that adding a second protocol does not stall
  maintenance.

## Related ADRs

- [ADR-008](ADR-008-file-first-trust-levels.md) — magnets are copied; pages are never opened.
- [ADR-003](ADR-003-no-persistence-in-v0.1.md) — why download state is in memory.
- [ADR-004](ADR-004-advisory-risk-labels.md) — risk enforcement for downloads.
- [ADR-005](ADR-005-federated-providers.md) — the torrent provider that supplies magnets.
