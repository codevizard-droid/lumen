# ADR-001: Desktop stack — Tauri 2 + Rust over Electron

Status: SUPERSEDED
Date: 2026-11-25
Record type: Retrospective
Implemented in: v0.1.0 (2026-11-21)
Supersedes: —
Superseded by: ADR-015 (native Rust GUI / Slint; implemented in v0.1.7, Tauri/React removed)

## Context

Lumen is a cross-platform desktop client with a small, highly interactive UI and a
network/filesystem-heavy backend:

- federated HTTP requests to several providers;
- streaming downloads with progress, pause, resume, and local file writes;
- source-aware resolution of pages to release assets;
- a React interface with animation and a dark, custom design;
- distribution as Linux and Windows installers, eventually with signing and
  auto-update;
- a small team and no desire to operate a backend.

The two realistic starting points were Electron (mature, web-first, Node.js
backend) and Tauri (OS WebView, Rust backend, small binaries). The choice was made
before this record and is embodied in v0.1.0: Tauri 2, Rust 2024, React 19,
TypeScript, Tailwind CSS 4, Vite.

This ADR records the decision and the costs that come with it.

## Goals

- Small installers and low idle memory on Linux and Windows.
- Native HTTP streaming and filesystem access without a Node.js sidecar.
- A secure boundary between the web UI and privileged operations.
- Fast startup and desktop-native behaviour.
- A productive UI workflow with modern web tooling.
- Cross-platform builds from CI, with a path to macOS, signing, and auto-update.
- No mandatory backend and no bundled browser runtime if avoidable.

## Options Considered

### Option A — Electron + React + Node.js

**Advantages**

- Mature ecosystem, abundant documentation, and a large hiring/contributor pool.
- Consistent Chromium rendering on every platform.
- Straightforward Node.js backend for HTTP and filesystem work.
- Well-understood packaging, signing, and auto-update tooling.
- Fewer platform-specific WebView surprises.

**Disadvantages**

- Large installers and high idle memory; Chromium and Node are bundled.
- A bigger attack surface: Node integration, preload bridges, and the Chromium
  update cadence.
- More runtime overhead for a small utility.
- Streaming and filesystem work would either live in Node or require a second
  native component.
- Contradicts the "small, fast, native-feeling" product principle.

### Option B — Tauri 2 + Rust + React (chosen)

**Advantages**

- Uses the operating system WebView; binaries and installers are much smaller.
- Rust backend is a natural fit for concurrent HTTP, streaming, and file I/O.
- Capability-based permissions for Tauri commands and plugins.
- No Node.js runtime in production; the frontend is static assets.
- Strong release profile options (LTO, stripping, `panic = "abort"`).
- CI can build Linux and Windows bundles from one repository.

**Disadvantages**

- WebView differences: WebKitGTK on Linux vs WebView2 on Windows; rendering and
  media behaviour can diverge.
- Linux requires system libraries (WebKitGTK, GTK, appindicator) and packaging
  knowledge.
- Rust has a steeper learning curve and a smaller contributor pool for a small
  project.
- Tauri 2 is younger than Electron; APIs and plugin behaviour still evolve.
- Debugging crosses JavaScript, Rust, and the OS WebView.
- Auto-update and signing still require deliberate work.

### Option C — Native toolkit (Qt, GTK, Slint) + Rust

**Advantages**

- Best performance and platform integration.
- No WebView variability.
- Full control over accessibility and native widgets.

**Disadvantages**

- Much slower UI iteration for a design-heavy interface.
- Reimplementing the web design system and animations is expensive.
- Smaller talent pool for the chosen toolkit.
- Higher risk of a polished-looking but unfinished UI.

### Option D — Flutter

**Advantages**

- Single UI codebase with consistent rendering.
- Good animation and layout tooling.
- Growing desktop support.

**Disadvantages**

- Dart ecosystem and native plugin maturity on desktop.
- Larger runtime than Tauri; not obviously smaller than Electron.
- Filesystem/network work would still need platform channels or Rust.
- Less reuse of the existing web/React skills and assets.

## Decision

Use **Tauri 2** with a **Rust** backend and a **React + TypeScript** frontend.

- All privileged operations (search, resolution, downloads, filesystem paths) are
  Rust commands exposed through Tauri.
- The frontend is a static Vite build loaded by the OS WebView.
- Plugins are kept minimal; the opener plugin is the only current UI-facing
  plugin.
- The app must remain buildable on Linux and Windows from CI, with macOS treated
  as a separate platform commitment.
- Migrating to Electron or another runtime requires a new ADR; it is not a
  drive-by change.

## Rationale

Lumen's workload is dominated by network and disk I/O, not by compute or complex
native widgets. Tauri gives the project a small footprint and a native backend
without giving up the web UI workflow. The capability model is a better security
starting point than a Node-enabled renderer, and the Rust core keeps streaming
and file handling in one place.

Electron would have been faster to start and more predictable across platforms,
but it would contradict the product's size and performance principles for a
utility that should feel lightweight. The WebView risk is real, but it is
manageable with a conservative UI, a platform test matrix, and pinned versions.

## Consequences

### Positive

- Small installers and low idle memory compared with Electron-class apps.
- Native HTTP streaming and file writes without a Node sidecar.
- A single Rust core for search, resolution, and downloads.
- Explicit command surface and capability configuration.
- Fast startup and a desktop-native distribution model.
- CI can produce Linux and Windows bundles from the same source.

### Negative

- WebView fragmentation: CSS, media, fonts, and input behaviour must be tested on
  both WebKitGTK and WebView2.
- Linux users need WebKitGTK/GTK dependencies; some distributions lag.
- Rust increases the barrier for frontend contributors and slows some changes.
- Tauri/plugin upgrades can require coordinated frontend and backend changes.
- Debugging spans three layers and is slower than a pure web app.
- Signing, notarisation, and auto-update remain project work, not free features.

### Risks

- **A required UI capability is missing or broken in a target WebView.** Mitigate
  with a conservative UI, early platform smoke tests, and a documented fallback.
- **Tauri breaking changes or plugin abandonment.** Pin versions, keep the plugin
  surface small, and budget upgrade time.
- **Contributor scarcity.** Document the architecture, keep the Rust surface
  small, and provide good first issues.
- **Linux packaging drift.** Test on current Ubuntu LTS and a rolling distro;
  document dependencies.
- **Security misconfiguration** (for example a disabled CSP or over-broad
  capabilities). Treat the Tauri config as security-sensitive and review it.

### Revisit triggers

Revisit this decision only if:

- a required capability cannot be delivered on a supported WebView;
- Tauri's security or maintenance posture becomes unacceptable;
- packaging/signing becomes a structural blocker;
- the project's scope changes enough that a bundled Chromium is justified.

Any migration is a new ADR with a migration plan, not an incidental rewrite.

## Related ADRs

- [ADR-008](ADR-008-file-first-trust-levels.md) — how the backend boundary is used for resolution and file grouping.
- [ADR-006](ADR-006-http-only-downloads.md) — the download engine that relies on the Rust core.
