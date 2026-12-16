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

- `LICENSE` — GNU Affero General Public License v3.0 text;
- `NOTICE` — copyright and license statement (`AGPL-3.0-or-later` with
  third-party notices);
- `package.json` — `"license": "AGPL-3.0-or-later"`;
- `src-tauri/Cargo.toml` — `license = "AGPL-3.0-or-later"`.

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

- `LICENSE` contains the AGPLv3 text; `NOTICE` states the licence and
  third-party components.
- Package metadata in `package.json` and `src-tauri/Cargo.toml` declares
  `AGPL-3.0-or-later`.
- Releases, README and installer documentation point to the licence and source
  repository.
- Third-party dependencies keep their own licences; new dependencies must remain
  compatible with AGPL-3.0-or-later distribution.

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
