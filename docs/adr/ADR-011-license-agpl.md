# ADR-011: Licence — GNU AGPL-3.0-or-later

Status: APPROVED
Date: 2026-12-16
Record type: Retrospective
Implemented in: repository metadata and `LICENSE`/`NOTICE`
Supersedes: [ADR-007](ADR-007-open-source-strategy.md)
Superseded by: —

## Context

ADR-007 recorded the open-source strategy question while the repository had no
`LICENSE` file: default copyright applied, contributions were ambiguous, and
distribution channels such as package repositories expect a recognised licence.
ADR-007 listed options including Apache-2.0 but remained PROPOSED.

The repository now ships:

- `LICENSE` — the verbatim GNU Affero General Public License v3.0 text;
- `NOTICE` — copyright, licence and third-party component statement;
- `license = "AGPL-3.0-or-later"` in `crates/lumen-app/Cargo.toml`,
  `crates/lumen-core/Cargo.toml`, `crates/lumen-sign/Cargo.toml` and
  `spike/slint-ui/Cargo.toml` (the earlier `package.json` and
  `src-tauri/Cargo.toml` metadata was removed with the Tauri stack in 0.1.7);
- `TRADEMARK.md` — name/logo policy for forks;
- `THIRD_PARTY_NOTICES.md` and `licenses/` — per-crate attributions and
  verbatim third-party licence texts.

The owner wants the project to stay free and open, and does not want closed
forks of the app to be distributed or offered as a network service without
sharing their source. The project is still small enough that choosing a strong
copyleft licence now is simpler than relicensing later.

## Goals

- Use a recognised OSI-approved free software licence.
- Allow use, modification, redistribution and commercial use under the same
  terms, including distribution in Linux distributions and package managers.
- Prevent proprietary closed-source forks and network-hosted closed derivatives.
- State the licence consistently in source metadata, installers, and docs.
- Keep third-party notices intact.

Non-goals:

- dual licensing or a proprietary commercial edition;
- a Contributor License Agreement/CLA process (not yet required; future
  contributions may add a DCO/CLA if relicensing ever becomes necessary);
- changing the licence of third-party dependencies.

## Options Considered

### Option A — MIT or Apache-2.0 (permissive)

**Advantages**

- Maximum adoption; familiar to companies and package managers.
- Simple compliance for downstream forks.

**Disadvantages**

- A third party can take the app, add closed improvements, and ship a
  proprietary or SaaS version without contributing back.
- Does not match the owner's preference for keeping derivatives open.

### Option B — GPL-3.0-or-later

**Advantages**

- Strong copyleft for distributed binaries; widely recognised.

**Disadvantages**

- Loophole for network services: a GPL fork offered as a hosted service does not
  trigger source-disclosure obligations.

### Option C — AGPL-3.0-or-later (chosen)

**Advantages**

- Strong copyleft for both distributed binaries and network use.
- Recognised OSI/FSF licence; accepted by major distributions (with standard
  packaging practices) and compatible with the project's Rust/JS dependencies.
- Keeps improvements open even if Lumen or a fork is offered as a service.
- Allows commercial use and paid support under the same terms.

**Disadvantages**

- Some companies avoid AGPL dependencies or distributions.
- Downstream redistribution must provide corresponding source and preserve
  notices; licence compatibility must be checked when adding dependencies.
- The network clause is broader than a desktop app strictly needs today, but it
  closes the hosted-fork loophole pre-emptively.

### Option D — Proprietary / source-available

**Advantages**

- Maximum control over commercial terms.

**Disadvantages**

- Contradicts the open-source and inspection values of the project; blocks
  distribution packaging; requires legal infrastructure.

## Decision

License Lumen under **GNU Affero General Public License v3.0 or later**
(`AGPL-3.0-or-later`):

- `LICENSE` contains the verbatim AGPLv3 text (it must not be edited);
  `NOTICE` states the copyright, licence and third-party components.
- Cargo package metadata in `crates/lumen-app`, `crates/lumen-core`,
  `crates/lumen-sign` and `spike/slint-ui` declares `AGPL-3.0-or-later`, and
  source files carry SPDX headers.
- `TRADEMARK.md` reserves the Lumen name, logo and application identity so a
  fork cannot present itself as Lumen.
- Releases, README and installer documentation point to the licence and source
  repository; release archives and installers bundle `LICENSE`, `NOTICE`,
  `TRADEMARK.md`, `THIRD_PARTY_NOTICES.md` and `licenses/`.
- Third-party dependencies keep their own licences; new dependencies must remain
  compatible with AGPL-3.0-or-later distribution.

## Implementation (2026-12-22 audit)

A pre-release licensing audit found and fixed several gaps:

- `LICENSE` was not the official AGPLv3 text: it was a shortened/paraphrased
  variant with a truncated final paragraph. It is now replaced byte-for-byte
  with the official GNU AGPL-3.0 text from <https://www.gnu.org/licenses/>.
- `NOTICE` still credited Tauri and React (removed in 0.1.7) and referred to
  `package-lock.json`. It now credits the components actually shipped (Slint
  1.19 under GPL-3.0-only, Noto Sans under SIL OFL 1.1, Rust crates), names the
  source repository and points to the trademark policy.
- `THIRD_PARTY_NOTICES.md` (generated by
  `scripts/generate-third-party-notices.py` from `cargo metadata`, 877
  third-party crates) and `licenses/` (verbatim texts for every licence
  expression in the dependency graph, plus `GPL-3.0-only.txt` for Slint and
  `OFL-1.1.txt`) were added. The embedded fonts' copyright notice is in
  `crates/lumen-app/fonts/OFL.txt`.
- `TRADEMARK.md` was added: AGPL covers the code, but the Lumen name, star logo,
  icons, `com.lumen.search` id and official release/update identity are not
  licensed to forks; forks must rename, re-icon and use their own application
  id while remaining AGPL with corresponding source available.
- Every Rust and Slint source file now starts with
  `Copyright (C) 2024-2026 Lumen Contributors` and
  `SPDX-License-Identifier: AGPL-3.0-or-later`.
- Release packaging bundles the licence files: the Linux `tar.gz` includes them
  at the archive root, the AppImage under `usr/share/doc/lumen/`, and the NSIS
  installer shows `LICENSE` as a licence page and installs the files into
  `$INSTDIR` and `$INSTDIR\licenses`; the Windows `LegalCopyright` metadata
  now carries the copyright notice and licence.
- The in-app About dialog shows the copyright, licence, source link, accurate
  third-party list and the trademark notice, satisfying the AGPL interactive
  notice expectations.

## Rationale

AGPL-3.0-or-later satisfies the owner's goal: users can inspect, modify and
redistribute Lumen (including commercially), while closed forks and hosted
closed derivatives must publish their source under the same licence. It is a
standard, well-understood licence that package repositories recognise, unlike
permissive licences that would allow a closed fork to capture the product.

The desktop app does not currently run a network service, but adopting AGPL
now avoids a later relicensing problem if a sync or web component is added and
removes ambiguity around the hosted-service scenario.

## Consequences

### Positive

- The project is legally open source with clear reuse and redistribution terms.
- Improvements to forks must be shared back under the same licence.
- Distribution channels and contributors have an explicit licence to rely on.
- No separate proprietary/commercial licence negotiation is needed for ordinary
  use.

### Negative

- Some organisations prohibit AGPL software; they will not adopt it.
- Redistributors and hosted services must provide corresponding source and
  notices.
- Relicensing later would require permission from every copyright holder.

### Risks

- **Licence compatibility of dependencies.** Mitigation: check licences when
  adding crates/npm packages; incompatible dependencies cannot be linked or
  bundled.
- **Missing notices in binary distributions.** Mitigation: ship `LICENSE` and
  `NOTICE` references in README/release and keep them in the repository.
- **Confusion with old ADR-007.** Mitigation: ADR-007 is marked SUPERSEDED and
  links here.

### Revisit triggers

- The project wants a permissive or dual-licence model (requires consent of all
  copyright holders).
- A dependency with incompatible licensing becomes essential.
- The project adds a hosted service with separate terms.

## Related ADRs

- [ADR-007](ADR-007-open-source-strategy.md) — superseded open-source strategy
  record (Apache-2.0 was one proposed option).
