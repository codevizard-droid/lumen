# ADR-013: Platform-specific driver sources; Linux uses distribution packages

Status: APPROVED
Date: 2026-12-16
Record type: Retrospective
Implemented in: v0.1.6
Supersedes: —
Superseded by: — (read-only scope amended by [ADR-014](ADR-014-privileged-driver-install.md))

## Context

The driver centre in v0.1.2 has one source: the Microsoft Update Catalog. It takes
a PnP hardware ID, searches the catalogue, and returns `.cab`/`.msu` download
links. That is correct on Windows and useless everywhere else:

- a Linux build still queries `catalog.update.microsoft.com` and offers Windows
  driver packages, which cannot be installed;
- the results page is hardcoded to say "Official • Microsoft Catalog" and tells
  the user to open Device Manager, which does not exist on Linux;
- the download is named `<title>.cab` regardless of the real artifact.

Linux does not work that way. The kernel and `linux-firmware` already contain the
drivers for AMD and Intel graphics, network cards, storage controllers, and most
other devices. Only a few vendors ship an out-of-tree module, and the dominant
case is the proprietary NVIDIA driver, which every distribution packages in its
own repository. The package is installed by the distribution's package manager,
not by a Windows driver store.

Two properties of the existing code matter:

- the UI and the backend share one `search_drivers` command, so the platform
  choice must be made in Rust, not by asking the user;
- the project builds and tests on all three platforms, including a Windows CI
  runner that runs `cargo test --lib`. Parsing and routing logic must therefore
  be testable without the target OS.

## Goals

- Never send a Linux query to the Microsoft Update Catalog, and never offer a
  Windows package on Linux (or the reverse).
- Resolve a real, downloadable package on Linux for the distributions the
  project can support without bundling a package manager.
- Be honest when there is nothing to download: AMD and Intel graphics have no
  separate driver package, and an unknown distribution has no package source.
- Keep the backend read-only: query package metadata, never install, never
  invoke `sudo`, never modify the system.
- Keep parsing and routing pure so they are tested on every platform.
- Reuse the existing download engine and the ADR-004 risk vocabulary.

Non-goals:

- installing or configuring drivers automatically — handled separately by
  [ADR-014](ADR-014-privileged-driver-install.md);
- detecting the GPU model beyond its PCI vendor id;
- downloading vendor `.run` installers or third-party driver packs;
- supporting macOS or distributions outside the Arch/Debian/Fedora families;
- resolving AMD/Intel firmware packages separately from a system update.

## Options Considered

### Option A — Keep the Microsoft catalogue on every platform

**Advantages**

- One code path, no new parsing, no new failure modes.
- The catalogue does contain drivers for hardware that also ships on Linux.

**Disadvantages**

- The packages are Windows binaries and cannot be installed on Linux.
- The UI promises something the platform cannot do, which violates the honesty
  principle.
- A user who trusts the result wastes a download and learns nothing.

### Option B — Scrape vendor download pages (NVIDIA `.run`, AMD, Intel)

**Advantages**

- Vendor-official artifacts for every platform.
- Independent of the distribution and its repositories.

**Disadvantages**

- `.run` installers require root, replace distribution-managed files, and break
  on kernel updates; distributions explicitly discourage them.
- Fragile HTML scraping per vendor and per product family.
- No signature or checksum verification in the app, so the download would carry
  an unearned sense of authority.
- Much larger surface than the distribution's own metadata.

### Option C — Distribution package sources (chosen)

**Advantages**

- The package is the one the distribution supports, signed by it, and upgraded
  with the rest of the system.
- The URL can be resolved with the local tooling that already knows the mirror,
  the architecture, and the repository state.
- Honest errors are easy: "AMD/Intel use the in-kernel driver", "unknown
  distribution".
- The app stays read-only: `pacman -Sp` prints, `apt-get --print-uris` prints.

**Disadvantages**

- Three code paths (Arch, Debian, Fedora) plus a fallback.
- Fedora needs a remote metadata fetch because rpmfusion is a separate repository
  that may not be enabled yet.
- The resolved package name and version change over time; the UI must show what
  was actually resolved rather than a fixed product name.
- Only NVIDIA is covered, because it is the only common out-of-tree graphics
  module.

### Option D — Flatpak/Snap or a generic "firmware" search

**Advantages**

- One cross-distribution channel.

**Disadvantages**

- Neither can install a kernel module into the host kernel.
- A generic firmware search would return packages unrelated to the device and
  invite the user to install the wrong thing.

## Decision

Route driver queries by platform in `device::route_query` and execute the route in
`search::driver`:

- **Windows** — the Microsoft Update Catalog, unchanged. Only a PnP hardware ID
  is accepted.
- **Linux** — the running distribution's package source, chosen by
  `/etc/os-release`:
  - Arch and derivatives: `pacman -Sp --print-format '%f|%l|%v'`; pick the
    kernel-module package out of a virtual package's expansion (prefer `dkms`,
    skip `-utils`, `lib32`, and `file://` cache paths);
  - Debian and derivatives: `apt-get --print-uris --yes download`;
  - Fedora: read rpmfusion's `repodata/repomd.xml`, follow the `primary`
    location, gunzip `primary.xml`, and pick the newest matching package;
  - anything else: an error naming the system update command instead of a
    package.
- **Only the NVIDIA vendor id (`10DE`) resolves to a package.** AMD (`1002`) and
  Intel return an explanation that the driver is in the kernel and
  `linux-firmware`, plus the command that updates the system.
- **Downloading never elevates privileges.** The download engine only fetches the
  package. Installation is a separate, confirmed, privileged step specified in
  [ADR-014](ADR-014-privileged-driver-install.md); this ADR only guarantees that
  the package offered for installation is the one the distribution publishes.
  The resolved task and its `driver_hardware_id` are persisted in SQLite
  (ADR-009), so a completed download keeps its provenance across restarts.
- **Risk is `caution`.** A driver package is attributed and executable, which is
  `caution` in the ADR-004 matrix, never `safe`. The package still goes through
  the same download engine and its `.part`/atomic-rename rules as any other
  file (the HTTP engine's rules; ADR-006 is superseded by ADR-010).
- **Parsing is pure.** `parse::{pacman_entries, pick_package, apt_uris,
  rpm_packages, primary_href}` take text and return data, so the Windows CI
  runner tests the Linux parsers and vice versa.

## Rationale

The distribution is the only party that can say "this is the driver for this
release of this kernel". Resolving its package keeps the app a downloader rather
than a package manager, keeps the system consistent, and keeps the claim honest:
the result is a real package from a real repository, not a guess from a Windows
catalogue. Vendor installers were rejected because they require root, fight the
package manager, and would need per-vendor scraping with no verification.

Making the platform a data value (`Platform` in `device.rs`) rather than a
`cfg!`-only branch is what allows the routing and parsing tests to run on the
Windows CI runner; otherwise half the new code would be untested.

## Consequences

### Positive

- A Linux build never contacts the Microsoft catalogue, and a Windows build never
  offers a `.rpm`.
- The user sees the real package name, version, source, and install command.
- The UI copy and the install instructions follow the platform.
- AMD and Intel users get an explanation instead of a dead end.
- The Linux parsers are covered by unit tests that run everywhere.

### Negative

- Three Linux code paths to maintain, and Fedora depends on rpmfusion's public
  metadata being reachable.
- Results are only as fresh as the local package databases; a stale cache
  produces a stale URL or a `file://` entry that is rejected with a hint.
- The driver centre is less useful on Linux than on Windows: there is exactly one
  package to offer in the common case.
- `pacman -Sp` and `apt-get --print-uris` are distribution-specific command
  contracts that can change.

### Risks

- **Command output changes.** Mitigation: the parsers ignore unknown lines and
  the unit tests pin the formats; a failure surfaces as an honest "could not
  resolve" error, not a wrong download.
- **Repository state differs from the mirror.** A resolved URL can 404 if the
  mirror rotates. Mitigation: the download fails visibly in the drawer and can be
  retried after refreshing the databases.
- **Users expect the app to install the driver.** Mitigation: installation is an
  explicit, confirmed step (ADR-014) that names the package and the command.
- **A future distribution family is unsupported.** Mitigation: the family is an
  explicit enum and `Other` fails closed with the update command.
- **NVIDIA packaging diverges** (for example a new driver branch). Mitigation:
  resolve by virtual package name (`nvidia`, `nvidia-driver`, `akmod-nvidia`) and
  rank the returned candidates instead of hardcoding file names.

### Revisit triggers

- A distribution family with a different package manager becomes a target.
- NVIDIA ships an in-tree driver for the covered generations.
- The project adds signature or checksum verification (the resolved package would
  then carry a stronger claim).
- The driver centre grows another system-changing action beyond the confirmed
  install recorded in [ADR-014](ADR-014-privileged-driver-install.md).

## Related ADRs

- [ADR-014](ADR-014-privileged-driver-install.md) — the privileged install step
  for the package this ADR resolves.
- [ADR-004](ADR-004-advisory-risk-labels.md) — a driver package is attributed and
  executable, so its advisory label is `caution`.
- [ADR-009](ADR-009-sqlite-persistence.md) — download tasks and driver
  provenance are persisted locally.
- [ADR-010](ADR-010-embedded-bittorrent.md) — supersedes the HTTP-only scope
  (ADR-006); the package is fetched by the same HTTP engine, with `.part` files
  and atomic rename.
- [ADR-008](ADR-008-file-first-trust-levels.md) — results are files with a source
  and a trust level, not pages.
- [ADR-005](ADR-005-federated-providers.md) — a platform is another provider
  selection, resolved locally.
