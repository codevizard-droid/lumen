# ADR-003: No persistence layer in v0.1 (SQLite/JSON deferred)

Status: PROPOSED
Date: 2026-11-25
Record type: Retrospective
Implemented in: v0.1.0 (2026-11-21)
Supersedes: —
Superseded by: — (expected to be superseded by a persistence ADR before M2)

## Context

Lumen needs to track downloads: URL, title, total size, progress, speed, status,
and output path. v0.1.0 keeps this state in an in-memory `HashMap` inside a Tauri
managed state object. Nothing is written to a database or a settings file.

The product also has no history, no saved preferences, and no crash recovery.
Downloaded files remain on disk, but the task list disappears when the app
closes. A paused download cannot be resumed after a restart because the task
metadata is gone.

The obvious future options are SQLite, JSON/TOML files, or an embedded
key-value store. Choosing one now would force a schema and a migration story
before the product knows what it needs.

## Goals

- Ship v0.1 without a premature schema or migration burden.
- Keep the app small and dependency-light.
- Avoid data corruption and concurrency bugs.
- Keep local state private and easy to delete.
- Preserve a clear path to durable history, queue, and settings.
- Do not silently introduce a database in a feature branch.

## Options Considered

### Option A — SQLite now (rusqlite/sqlx)

**Advantages**

- Mature, transactional, crash-safe storage.
- Efficient queries for history, queue, and search.
- Well-understood migrations.
- Handles concurrent access better than a JSON file.

**Disadvantages**

- Requires a schema and migrations before the product knows its data model.
- Adds a native dependency and build complexity on Windows/Linux.
- More code and tests for a feature (history) that does not exist yet.
- A local query history has privacy implications that need a product decision.
- Overkill for a handful of in-memory tasks.

### Option B — JSON/TOML files now

**Advantages**

- Simple, inspectable, easy to back up.
- No native dependency.
- Good enough for a small settings file.

**Disadvantages**

- Whole-file rewrites on every change; risk of corruption on crash.
- No transactions or concurrent writers.
- Manual schema/version handling.
- Queue progress updates would cause excessive writes.
- A poor fit for download history that may grow.

### Option C — In-memory only (chosen for v0.1)

**Advantages**

- Zero persistence code, zero migrations, zero corruption.
- No local history by default — the strongest privacy default.
- Fast and simple.
- Forces the product to decide what is worth storing and why.

**Disadvantages**

- History and paused tasks are lost on restart.
- Settings are derived at runtime and cannot be changed persistently.
- Orphaned `.part` files (once introduced) need a cleanup policy.
- Users cannot see completed downloads after restarting.
- A future migration starts from nothing, but must still define semantics.

### Option D — Embedded key-value store now (redb, sled, tauri-plugin-store)

**Advantages**

- Simpler than SQLite for settings and small state.
- Atomic writes and typed values.
- Less schema ceremony.

**Disadvantages**

- Another dependency and another data format to learn.
- Still needs a schema/version strategy for queue/history.
- May not fit relational queries later.
- Chooses a storage engine before requirements are known.

## Decision

For v0.1.x, use **in-memory state only**. Do not add SQLite, JSON persistence, or
an embedded key-value store without a new ADR.

- Download tasks live in `DownloadManager` for the lifetime of the process.
- Downloaded files remain on disk; task metadata does not.
- Settings are constants or derived at runtime.
- Before queue/history/settings persistence is implemented (roadmap M2), write a
  new ADR comparing the options against concrete requirements and privacy
  policy.

This ADR does **not** choose SQLite as the long-term answer. It records the
deliberate absence of persistence in v0.1.

## Rationale

Persistence is not just a storage choice; it is a product and privacy decision.
Once Lumen records history, it must define retention, clearing, export, crash
recovery, and migration. Doing that before the queue and history semantics exist
would produce a schema that is immediately wrong.

The in-memory model also matches the v0.1 scope: a stateless search-and-download
session. The cost — losing state on restart — is visible and acceptable for a
first release, provided it is documented honestly.

## Consequences

### Positive

- No database dependency, migrations, or corruption modes.
- No local search/download history by default.
- Smaller binary and simpler startup.
- Faster iteration while the product shape is still changing.
- The persistence decision will be made with real requirements.

### Negative

- History and paused downloads do not survive a restart.
- Partial files can be orphaned; without metadata, Lumen cannot reliably resume
  them later.
- The download directory is derived (portable `Downloads/Lumen` since v0.1.1) but
  not user-configurable; concurrency, language, and provider preferences cannot
  be persisted.
- Settings cannot be changed persistently.
- Users may expect a completed-download list after reopening the app.
- Future persistence will need a migration and a cleanup story for existing
  partial files.

### Risks

- **Data loss perception.** Users may believe a paused download is durable.
  Mitigation: document the limitation in the UI and fix it in M2.
- **Orphaned partial files.** Mitigation: `.part` naming, atomic rename, and a
  startup cleanup policy when persistence arrives.
- **Append/collision bugs.** The current engine resumes by file length and opens
  in append mode. Without metadata, a completed file can be mistaken for a
  partial one. Mitigation: DL-102 (`.part` + atomic rename + collision policy).
- **Premature persistence in a feature branch.** Mitigation: this ADR explicitly
  forbids it; the persistence ADR is a gate for M2.
- **Privacy drift.** Once history exists, it must be local, clearable, and
  documented. Mitigation: the persistence ADR must include a privacy section.

### Revisit triggers

Create a persistence ADR before implementing any of:

- download queue or history across restarts;
- settings that must survive a restart;
- saved searches or provider preferences;
- crash recovery;
- secret storage (which may use the OS keychain rather than the app database).

The ADR must compare SQLite, JSON with atomic writes, and an embedded KV store
against: queue size, write frequency, crash safety, migrations, concurrent
access, inspectability, binary size, privacy, and export/delete requirements.

## Related ADRs

- [ADR-006](ADR-006-http-only-downloads.md) — the in-memory download manager this decision describes.
- Future persistence ADR (not yet written; next available number is ADR-008).
