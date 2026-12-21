# ADR-015: Native Rust GUI toolkit (replace Tauri WebView/React with Slint)

Status: APPROVED
Date: 2026-12-20
Record type: Prospective
Implemented in: v0.1.7 (2026-12-21, stages 0–8)
Supersedes: ADR-001
Superseded by: —

## Context

Lumen 0.1.6 is a Tauri 2 application: the backend is Rust (`src-tauri/`, ~40
commands registered in `lib.rs`), while the entire interface is a React 19 +
Tailwind CSS 4 + framer-motion front end (~5000 lines across `src/App.tsx` and
16 components) rendered inside the operating system's WebView — WebKitGTK 4.1
on Linux, WebView2 on Windows.

The owner's goal is a desktop application that is fully Rust and genuinely
native: no browser engine, no WebView, no Chromium/WebKit "browserness". The
0.1.x line stays on Tauri until this migration is completed; the owner also
asked for a design with smooth launch/download/open animations and a more
polished visual language, and for an approach that will not have to be
rewritten a third time.

Recorded constraints and forces:

- Platforms: Linux (x86_64, Arch and other distributions) and Windows 10/11
  (x64); the Windows MSI was intentionally removed, only NSIS is shipped.
- The 0.1.6 hotfix showed the cost of the WebView boundary: a standalone
  binary built without `custom-protocol` silently opened the Vite dev URL and
  displayed a connection error page; WebKitGTK 4.1 is also a runtime
  dependency that breaks on distributions where the matching WebKitGTK/GTK
  combination is unavailable.
- Distribution: standalone binary + `install.sh` tar.gz, AppImage, Windows
  NSIS `.exe`; Minisign signatures and `latest.json` drive the auto-updater
  (ADR-012). Slint/egui/iced binaries are ordinary native executables and
  need no WebView runtime.
- Interface needs: i18n in English/Ukrainian/Russian (Cyrillic + Latin), rich
  text input, virtualized tile/list views, modal dialogs and confirmations,
  live progress animation, dark pastel theme, keyboard-first navigation.
- The app is AGPL-3.0-or-later (ADR-011). Any toolkit licence must be
  compatible with that.
- Team: effectively a single developer plus AI agents; maintenance and
  build-time simplicity matter as much as visual quality.

## Goals

- One native Rust binary per platform; no WebView, no HTML/CSS/JS runtime.
- Design system that supports the existing pastel identity, the four-point
  star mark (`Installers/linux/lumen.svg`) and the requested animations
  (launch, download, open) without fighting the toolkit.
- A stable, documented API with a credible long-term maintenance story, so
  the UI does not need a third rewrite.
- Keep the Rust backend logic (search providers, resolver, downloader,
  torrents via `librqbit`, SQLite via SQLx, driver centre, updater, AV scan)
  and its tests intact; only the presentation and IPC layer change.
- During migration the Tauri app remains shippable, and the final cutover
  preserves the update channel so installed 0.1.6 users can receive 0.1.7.

Non-goals:

- Redesigning search, trust, download or driver semantics (no roadmap feature
  work is allowed during the rewrite).
- Mobile/macOS targets, embedded targets, web deployment.
- Adopting an HTML/CSS renderer without a WebView (e.g. Blitz/HTML-native
  engines) as a "shortcut": it keeps the web-component mental model and adds
  a second immature runtime.

## Options Considered

### Option A — Slint (recommended)

Declarative `.slint` UI language compiled into the Rust binary, triple
licensed GPLv3 / royalty-free / commercial. The GPLv3 path is compatible with
Lumen's AGPL-3.0-or-later licence; the royalty-free desktop licence is also
available for non-embedded apps.

**Advantages**

- Declarative markup with built-in property animations, transitions, states
  and easing curves; layout primitives (`HorizontalLayout`, `VerticalLayout`,
  `GridLayout`) and `ListView` with models cover the tile and table views.
- Stable 1.x public API with documented compatibility guarantees, unlike the
  0.x line of egui and iced.
- Pure-Rust renderers (femtovg, software) and winit windowing; no Skia/WebView
  C++ dependency, small binary, crisp text rendering.
- Styling and theming are first-class: the pastel palette can live in one
  global `Theme` struct and be bound in every component; live preview helps
  iterate on look and motion.
- Good fit for the existing pixel-art-free design: rounded cards, glows
  (via shadows/gradients or pre-rendered assets), badges, progress rings.

**Disadvantages**

- A second language (`.slint`) in the repository; business logic stays in Rust
  and talks to UI through generated properties/callbacks, which needs a clean
  view-model boundary.
- Smaller ecosystem than egui/iced; some complex widgets (rich text tables,
  date pickers) must be composed manually.
- Accessibility and IME support are less complete than on native toolkits;
  needs explicit verification for Ukrainian/Russian keyboard input on
  Wayland/X11 and Windows.
- Custom canvas drawing requires the Canvas/Path primitives or an image
  texture; unusual visual effects may need more work.

### Option B — egui / eframe

Immediate-mode pure-Rust GUI, very large community, MIT/Apache-2.0.

**Advantages**

- Fastest to write and iterate in pure Rust; no separate UI language.
- Huge widget set, excellent for tools/debug UIs, easy custom painting.
- Permissive licence, no compatibility question.

**Disadvantages**

- Immediate-mode layout makes pixel-perfect polished design, transitions and
  form state harder; animations are manual per-widget values.
- Still 0.x with frequent breaking API changes every few releases — the
  "third rewrite" risk is real.
- Accessibility is weak; text editing/IME and complex focus traversal are
  rougher than in Slint/iced.
- Default look reads as "engineer tool" unless heavily restyled.

### Option C — iced

Elm-architecture pure-Rust GUI on wgpu, MIT/Apache-2.0.

**Advantages**

- Clean `Application`/`Message`/`view` model, good documentation, wgpu GPU
  rendering, custom widget composabilities.
- Permissive licence; strong for Rust-native retained UIs.

**Disadvantages**

- Also 0.x; API and widget ecosystem still maturing, and there are long gaps
  for advanced widgets (tables, inline editing, date/time pickers).
- Built-in animation/transition support is limited compared with Slint.
- The Elm message plumbing for ~40 commands and many event streams adds
  boilerplate without a visual builder.

### Option D — Freya / Dioxus Native

Dioxus component model rendering natively (historically via Skia).

**Advantages**

- React-like component model and hot reload; familiar to the current team.

**Disadvantages**

- Rendering stack is heavy and historically resource-hungry; Skia is C++ and
  contradicts the pure-Rust goal.
- Ecosystem churn and early-stage stability; the abstraction still imitates
  the web model rather than a native one.

### Option E — Makepad, GPUI, Xilem/Vello

**Advantages**

- Makepad is fast and visually striking; GPUI powers Zed; Xilem/Vello is
  Linebender's next-generation GPU stack.

**Disadvantages**

- Makepad's DSL and documentation are niche; GPUI's Linux support and public
  release are not stable; Xilem/Vello is explicitly experimental and subject
  to breaking changes. All three carry a high risk of a third rewrite.

## Decision

Adopt **Option A — Slint** as the native GUI toolkit, gated by a short
evaluation spike (Stage 0 below). Keep the Rust backend and its tests, extract
the command/event surface behind a transport-agnostic core, rebuild the UI in
Slint, then remove Tauri, React and Vite. The migration follows the staged
plan in `docs/ROADMAP.md`; no other feature development proceeds until the
cutover.

If Stage 0 proves a blocking defect (foreign-keyboard IME failure, Wayland
crash, unacceptable binary size/performance, or licence incompatibility),
stop and return to this ADR with evidence; do not silently switch toolkits.

## Rationale

Slint is the only option that combines (a) a genuinely native, pure-Rust
runtime, (b) declarative styling and animation primitives that match the
owner's visual requirements, (c) a 1.x compatibility promise that makes it a
credible long-term endpoint, and (d) a licence compatible with AGPL-3.0.
egui and iced are attractive for pure-Rust ergonomics, but their 0.x churn
and weaker motion/design story are exactly what would cause another rewrite.
The heavier options (Freya, Makepad, GPUI, Xilem) have either C++/immature
dependencies or uncertain Linux support.

## Consequences

### Positive

- No WebView/WebKitGTK/WebView2 runtime; fewer distribution failures (the
  0.1.6 class of bug disappears).
- Smaller install and memory footprint; faster cold start.
- One Rust toolchain and one declarative UI source; animation and theming
  become properties of the design system instead of React libraries.
- Backend logic is reused; the extraction of a core crate also makes provider
  and download tests independent of Tauri.

### Negative

- A substantial UI rewrite (~5000 lines of TSX to replace) and a new `.slint`
  language to maintain.
- Slint's desktop widget library is smaller; custom tiles, dialogs and the
  progress graph must be built from primitives.
- The auto-updater must be reimplemented outside `tauri-plugin-updater`
  (Minisign verification + download + restart) while keeping the same
  `latest.json`/signing key so 0.1.6 installs upgrade to the native build.
- Packaging/CI changes (NSIS payload, AppImage equivalent, Linux tarball,
  `.desktop`/icons) are needed at cutover.

### Risks

- Regression in keyboard/IME/accessibility or high-DPI rendering; mitigated
  by Stage 0 spike and per-stage manual QA on Linux (Wayland + X11) and
  Windows.
- Divergence between the Tauri UI and the Slint UI during the transition;
  mitigated by freezing features and shipping only the Slint app as 0.1.7.
- Slint licence interpretation for AGPL-3.0-or-later; mitigated by `GPLv3`
  option and documented attribution in About. Re-confirm before approval.

## Related ADRs

- ADR-001 — Desktop stack: Tauri 2 + Rust over Electron (superseded by this
  ADR; the Tauri/React code was removed in v0.1.7)
- ADR-009 — SQLite persistence (unchanged)
- ADR-010 — Embedded BitTorrent (unchanged)
- ADR-011 — Licence AGPL-3.0-or-later (constrains toolkit licence)
- ADR-012 — Minisign auto-update (updater UI moves to Slint; signature scheme
  and key stay the same)
