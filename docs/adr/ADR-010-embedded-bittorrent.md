# ADR-010: Embedded BitTorrent engine (`librqbit`) alongside HTTP downloads

Status: APPROVED
Date: 2026-12-16
Record type: Retrospective
Implemented in: v0.1.x (`torrent.rs`, `librqbit 9.1`)
Supersedes: [ADR-006](ADR-006-http-only-downloads.md)
Superseded by: —

## Context

ADR-006 limited v0.1.0 to HTTP(S) downloads and deferred torrents because a
BitTorrent client is a project of its own: DHT, trackers, peer discovery, piece
management, disk I/O, seeding policy, bandwidth control, legal exposure, and a
much larger attack surface.

Since then the search results include torrent sources (magnet links from the
torrent index provider), and the product promise is that results are files
downloadable inside the app, without opening a browser or an external client.
Copying magnet links out of the app breaks that promise. Reimplementing a
BitTorrent protocol stack would be wasteful and risky; an embedded library with
a mature implementation is preferable.

The app also needs torrent tasks to behave like other downloads: visible
progress and speed, pause/resume, cancellation, file selection and priority,
details, persistence across restarts, and the same local AV scanning after
completion. The existing SQLite persistence (ADR-009) is available for task
state.

## Goals

- Download magnet links inside Lumen without an external torrent client.
- Embed a maintained BitTorrent library rather than writing one from scratch.
- Integrate torrent tasks with the download drawer, persistence, events, and
  the antivirus scanner.
- Keep torrent traffic separate from the HTTP/HTTPS engine while sharing the
  same download folder and UX conventions.
- Be explicit about seeding and cleanup behaviour.

Non-goals:

- becoming a full-featured standalone torrent client (remote control, RSS,
  streaming player, plugin system);
- web seeding or browser-based peer protocols beyond what `librqbit` provides;
- silently seeding forever or hiding upload activity;
- replacing the HTTP engine for ordinary files.

## Options Considered

### Option A — Keep magnets as copy-only (ADR-006)

**Advantages**

- No torrent code, no seeding/legal surface, smaller binary.

**Disadvantages**

- Breaks the file-first download promise for a whole result category.
- Users must install another client and manually paste the link.

### Option B — Spawn an external torrent client

**Advantages**

- No protocol code in Lumen.

**Disadvantages**

- Requires a specific client to be installed and configured.
- No unified progress/UI or persistence.
- IPC and command-line differences per platform; still browser-like handoff.

### Option C — Implement a minimal BitTorrent engine in-house

**Advantages**

- Full control.

**Disadvantages**

- Large correctness and security risk (DHT, trackers, piece verification,
  choking, encryption, NAT).
- Diverts effort from search/download UX.

### Option D — Embed `librqbit` (chosen)

**Advantages**

- Mature Rust BitTorrent implementation with DHT, trackers, magnet parsing,
  file selection/priority and stats.
- Runs in-process on Tokio and integrates directly with Tauri events and SQLite.
- Pause/resume and cancellation map naturally to `ManagedTorrent` controls.

**Disadvantages**

- Adds a sizeable Rust dependency and its TLS stack.
- Seeding/upload behaviour comes from the library and must be managed honestly.
- Legal/content responsibility for torrent sources remains the project's.

## Decision

Use `librqbit = "9.1"` (features `default-tls`, `http-api-client`) in
`src-tauri/src/torrent.rs`:

- A `TorrentManager` wraps a `librqbit::Session` and `Api`, owns the database
  handle and `AppHandle`, and keeps in-memory task state.
- `torrent_start` add a magnet link (`AddTorrentOptions`), creates a persisted
  `TorrentTask`, and starts downloading into the Lumen downloads folder
  (`Downloads/Lumen`).
- A background loop polls `handle.stats()` every two seconds, updates progress,
  speeds, peers, files/trackers metadata, maps states to task statuses
  (`queued`, `downloading`, `paused`, `seeding`, `failed`), persists the task
  to `torrent_tasks`, and emits `torrent-progress` events to the UI.
- Commands exposed to the frontend:
  - `torrent_start(magnetUrl, saveDir)`;
  - `torrent_pause(taskId)` / `torrent_resume(taskId)`;
  - `torrent_cancel(taskId, deleteFiles)` — removes the task and optionally its
    files;
  - `torrent_set_priority(taskId, fileIndex, priority)` — file selection;
  - `torrent_details(taskId)` — name, files, peers, trackers, speeds, AV status;
  - `get_torrents`.
- On completion the file set is scanned by the same antivirus subsystem used for
  HTTP downloads; results are stored on the torrent task and cached in
  `av_cache`.
- Active torrent tasks are loaded from SQLite on startup and resumed/restarted
  when appropriate; paused tasks remain paused.
- Seeding while the app is open is part of `librqbit`'s normal operation and is
  visible in the UI (status `seeding`, upload speed). Magnet links remain an
  explicit source type; torrent results keep the advisory `caution` risk label.

## Rationale

`librqbit` is a focused, embeddable Rust client that matches the stack and
provides exactly the level of control Lumen needs (add magnet, pause/resume,
file priority, periodic stats). Writing a client in-house would duplicate a
well-understood protocol with a much higher bug and security risk, while
delegating to an external app would fail the no-handoff product principle.

Keeping torrent state in its own table and manager, while reusing the download
folder and AV scanner, gives users one drawer and one mental model without
entangling the HTTP engine's `.part` protocol with BitTorrent piece storage.

## Consequences

### Positive

- Magnet results download inside the app with live progress, peers, details and
  file selection.
- Torrent tasks survive restarts and appear alongside HTTP downloads.
- Completed torrent files are covered by the local AV scan and cache.
- No external client or browser dependency.

### Negative

- Binary size and dependency surface grow.
- The app now uploads while seeding, which users must be able to understand.
- Torrent source content can be illegal or harmful; takedown and content policy
  remain a project responsibility.

### Risks

- **Legal/content exposure.** Torrent indexes can reference infringing or
  malicious content. Mitigation: treat torrents as an explicit source with
  advisory caution labels, keep a content policy/takedown work item before 1.0,
  and do not bundle or promote specific indexes.
- **Bandwidth and seeding surprise.** Mitigation: show upload speed and seeding
  status clearly; cancellation removes tasks (and optionally files); revisit if
  users need seeding limits.
- **Malicious file content.** Mitigation: AV scan completed files and show
  threats; torrent metadata is not trusted.
- **Library bugs or abandonment.** Mitigation: `librqbit` is a maintained crate;
  the manager isolates it behind a small command surface so it can be replaced.
- **Persistence schema drift.** Mitigation: versioned migrations (ADR-009) and
  `files_json`/`trackers_json` treated as opaque metadata on the task row.

### Revisit triggers

- Users need seeding limits, global bandwidth caps or selective download of
  individual files from the details dialog.
- Streaming/media preview from torrents is proposed.
- The project needs its own DHT/tracker privacy mode.
- A legal takedown process or provider filtering becomes necessary.

## Related ADRs

- [ADR-006](ADR-006-http-only-downloads.md) — superseded HTTP-only scope.
- [ADR-008](ADR-008-file-first-trust-levels.md) — torrent results stay files
  with trust/risk labels.
- [ADR-009](ADR-009-sqlite-persistence.md) — `torrent_tasks` persistence and
  startup restore.
- [ADR-004](ADR-004-advisory-risk-labels.md) — advisory risk labels; executable
  torrent content is not considered safe.
