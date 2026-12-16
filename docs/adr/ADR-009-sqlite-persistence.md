# ADR-009: SQLite persistence for history, settings, downloads, and torrents

Status: APPROVED
Date: 2026-12-16
Record type: Retrospective
Implemented in: v0.1.x (`db.rs`, SQLx migrations; latest schema change in v0.1.6)
Supersedes: [ADR-003](ADR-003-no-persistence-in-v0.1.md)
Superseded by: —

## Context

ADR-003 deliberately shipped v0.1.0 with in-memory state only and required a new
ADR before any persistence was added. The product has since outgrown that
constraint:

- users expect the download list, paused transfers, and settings to survive a
  restart;
- search history and local settings (language, download folder, concurrency,
  auto-open preference) are part of the workflow;
- the embedded BitTorrent engine needs durable task records (ADR-010);
- the driver installer needs to remember which hardware ID produced a downloaded
  package so a completed driver download can be installed later (ADR-014);
- antivirus scan results are cached per SHA-256.

The state is local, single-user, and small. It must be crash-safe enough to
survive a killed process, inspectable for support, and easy to delete.

## Goals

- Persist download tasks, torrent tasks, search history, settings, and the AV
  cache across restarts.
- Restore active (`queued`, `downloading`, `paused`) download and torrent tasks
  on startup.
- Keep all data local to the application data directory; no telemetry or cloud
  storage.
- Support schema evolution through versioned migrations rather than ad-hoc
  `ALTER` code.
- Keep SQL access asynchronous so it does not block the UI or download loops.
- Be honest about what is stored and how users can remove it.

Non-goals:

- multi-user or remote database support;
- synchronising state across machines;
- storing file contents in the database;
- secret storage (keys belong in the OS keychain or files outside the repo).

## Options Considered

### Option A — In-memory only (keep ADR-003)

**Advantages**

- No schema, no migrations, no corruption modes.
- Smallest footprint.

**Disadvantages**

- Contradicts product expectations: paused downloads, settings and history
  vanish on restart.
- Cannot restore active tasks after a crash.
- Blocks the torrent and driver-install provenance features.

### Option B — JSON/TOML files with atomic replace

**Advantages**

- Human-readable and easy to export.
- No SQL engine in the binary.

**Disadvantages**

- Partial writes, lost updates and concurrent task updates need custom locking.
- Querying and indexing tasks becomes manual.
- Migrations are ad-hoc rewrites; crash recovery is weak.

### Option C — Embedded key-value store

**Advantages**

- Fast simple reads/writes.

**Disadvantages**

- Another dependency; queries and relational state (tasks, files, cache) are
  modelled poorly; inspectability is lower.

### Option D — SQLite through SQLx (chosen)

**Advantages**

- Single-file database, strong crash safety with WAL and transactions.
- Relation-friendly schema for tasks, settings, history, cache and torrents.
- Versioned migrations compiled into the binary (`sqlx::migrate!`).
- Async pool fits Tokio and Tauri commands.
- Inspectable with standard tools for support.

**Disadvantages**

- Adds SQLx and a bundled SQLite dependency to the binary.
- Schema changes require migrations and backward-compatible row mapping.
- Concurrent writes must be kept short to avoid lock contention.

## Decision

Use SQLite via SQLx in `src-tauri/src/db.rs`:

- Database file: `<app data dir>/lumen.db` (created on first run), WAL journal
  mode, foreign keys enabled, pool of five connections.
- Migrations live in `src-tauri/migrations/` and run at startup through
  `sqlx::migrate!`. Current schema:
  - `download_tasks` (HTTP downloads, including resolved `artifact`,
    `retry_count`, timestamps, and `driver_hardware_id` added by
    `20261216000001_driver_hardware_id.sql`);
  - `torrent_tasks` (BitTorrent state, files, trackers, peers, AV status);
  - `search_history`;
  - `settings` (key/value, defaults inserted by the initial migration);
  - `av_cache` (SHA-256 keyed scan result cache).
- The download engine persists task creation, progress, completion, failure,
  cancellation and deletion. Active HTTP tasks are loaded on startup and restored
  by `downloader::restore_task`; paused tasks stay paused and keep their `.part`
  file. Torrent tasks are restored through the torrent manager.
- Search history can be cleared from the UI; settings are managed through
  `db_get_setting`/`db_set_setting` and the settings dialog.
- All data stays in the local application data directory; nothing is sent over
  the network.

## Rationale

The data is relational enough (tasks, torrent files, cache entries, settings)
that SQLite is a natural fit, and SQLx migrations give a repeatable upgrade path
without inventing a custom file format. JSON files would require hand-built
locking and atomic-write logic for every task progress update, which the
downloader already performs frequently. A key-value store would make queries,
sorting and migration harder for little gain.

Keeping the database in the app data directory and using SQLite's standard file
format preserves local privacy and inspectability: users can clear search
history in-app and delete the database by removing the app data directory.

## Consequences

### Positive

- Download queue, paused transfers, settings, history and torrents survive
  restarts.
- Driver downloads carry `driver_hardware_id`, enabling installation from the
  downloads drawer later.
- Migrations are versioned and compiled into the release.
- AV scan results are not recomputed for unchanged files.
- No server, account or telemetry dependency.

### Negative

- A database file exists on disk and must be considered in privacy docs and
  uninstall instructions.
- Schema changes require a new migration and careful `Option`/default handling
  for older rows.
- SQLite pool and SQLx increase binary size and build time.

### Risks

- **Migration failure on upgrade.** Mitigation: migrations are additive (new
  nullable columns/tables), tested at startup, and the app reports failure rather
  than running on a half-migrated schema.
- **Database corruption or disk full.** Mitigation: WAL mode, short writes, and
  honest failure surfaced through download status; users can remove the database
  to reset state.
- **Sensitive history left on disk.** Mitigation: local-only storage, a clear
  history action, and uninstall scripts/docs that mention the app data folder.
- **Concurrent task progress updates.** Mitigation: the download manager keeps
  in-memory state authoritative while running and writes snapshots through a
  small pool; rows are keyed by task id.

### Revisit triggers

- Sync or multi-device history is proposed.
- The database grows beyond task/history scope or needs encryption at rest.
- Full export/import of all app data becomes a product requirement (settings
  import/export exists as a UI feature and may extend to tasks).

## Related ADRs

- [ADR-003](ADR-003-no-persistence-in-v0.1.md) — superseded in-memory-only scope.
- [ADR-006](ADR-006-http-only-downloads.md) — superseded download scope; torrents
  have their own record in [ADR-010](ADR-010-embedded-bittorrent.md).
- [ADR-010](ADR-010-embedded-bittorrent.md) — torrent task persistence relies on
  this database.
- [ADR-014](ADR-014-privileged-driver-install.md) — uses the persisted
  `driver_hardware_id` to connect a completed driver download to an install.
