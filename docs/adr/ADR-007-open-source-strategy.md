# ADR-007: Open-source strategy and licence

Status: SUPERSEDED
Date: 2026-11-25
Record type: Prospective
Implemented in: —
Supersedes: —
Superseded by: [ADR-011](ADR-011-license-agpl.md)

> **This ADR is not binding until the project owner replies `APPROVED` with a
> chosen option.** Until then, the repository remains under default copyright
> (all rights reserved), even though it is publicly visible.

## Context

Lumen's source is publicly visible at
`https://github.com/codevizard-droid/lumen`, and v0.1.x installers have been
distributed through GitHub Releases. There is **no `LICENSE` file** and no
licence statement in `README.md` or the package metadata.

This creates several problems:

- **Legally, the project is not open source.** Without a licence, default
  copyright applies: others generally may not copy, modify, or redistribute the
  code, even though they can view it and use GitHub's fork features under
  GitHub's terms.
- **Contributions are ambiguous.** There are no inbound contribution terms, no
  DCO/CLA, and no statement of what a contributor grants the project.
- **Distribution is constrained.** Package repositories and platforms (AUR,
  Flathub, distro packages, some corporate environments) expect a recognised
  licence. Without one, packaging and adoption are blocked or legally unclear.
- **The vision says "open to inspection".** That is a product intention, not a
  legal grant. Claiming "open source" without a licence would be dishonest.
- **The project is currently single-author.** The git history contains only the
  owner's commits, so relicensing is still simple. That will not remain true once
  outside contributions arrive.

At the same time, the owner may want to prevent closed forks, may want maximum
adoption, or may want to keep future commercial options open. Those goals point
to different licences and must be chosen explicitly.

## Goals

- Make the legal status of the code unambiguous.
- Allow use, modification, and redistribution under clear terms.
- Protect contributors and users with an explicit patent grant where possible.
- Enable distribution through package repositories and app platforms.
- Keep contribution terms simple enough for a small project.
- Match the Rust/Tauri ecosystem's expectations where practical.
- Preserve the project's ethical boundaries through trademark and policy, not
  through licence ambiguity.
- Avoid a choice that silently conflicts with the owner's sustainability plan.

### Goal conflicts to resolve

- **Maximum adoption vs. mandatory openness.** Permissive licences maximise
  adoption but allow closed forks. Copyleft keeps derivatives open but deters
  some corporate use.
- **Community contributions vs. future relicensing.** Without a CLA, relicensing
  requires permission from every contributor. With a CLA, some contributors
  refuse to participate.
- **Open source vs. commercial exclusivity.** A permissive licence cannot stop a
  competitor from selling a closed fork.

## Options Considered

### Option A — Apache-2.0

**Advantages**

- OSI-approved, widely understood, permissive.
- Explicit patent grant and patent-retaliation clause.
- Compatible with most corporate and distro policies.
- Includes a trademark carve-out (the licence does not grant trademark rights).
- Used by many Rust/Tauri-adjacent projects; familiar to contributors.
- Allows closed forks and commercial use, which maximises adoption.

**Disadvantages**

- Does not require derivatives to stay open.
- Slightly more ceremony than MIT (`NOTICE`, change notices).
- Not compatible with GPL-2.0-only code (though the project has no such
  dependency today).
- Cannot prevent a competitor from shipping a proprietary fork.

### Option B — MIT

**Advantages**

- The simplest and most familiar permissive licence.
- Extremely low friction for contributors and users.
- Compatible with almost everything.
- Short and easy to read.

**Disadvantages**

- No explicit patent grant.
- No trademark clause.
- Same closed-fork exposure as Apache-2.0.
- Less explicit about contributions and notices.

### Option C — GPL-3.0-or-later

**Advantages**

- Guarantees that distributed derivatives remain open source.
- Strong community signal; discourages proprietary forks.
- Includes an explicit patent grant.
- Compatible with many distro policies.

**Disadvantages**

- Deters some corporate and closed-source use.
- App-store and bundling policies can be awkward.
- Contributors must understand copyleft obligations.
- Does not prevent a competitor from offering a paid service around the code
  (though distributions must remain open).
- Overkill if the owner's goal is simply broad adoption.

### Option D — AGPL-3.0

**Advantages**

- Strongest copyleft, including network use.
- Closes the "SaaS loophole".

**Disadvantages**

- Primarily designed for network services; Lumen is a local desktop app.
- High confusion and adoption friction.
- Unlikely to provide practical protection for a desktop downloader.
- Can scare away contributors and packagers.

### Option E — Source-available (FSL, BUSL, custom)

**Advantages**

- Can delay or prevent competing commercial use.
- Keeps the source inspectable.
- Can protect a commercial model.

**Disadvantages**

- Not OSI open source; cannot honestly be marketed as open source.
- Incompatible with many distro and package policies.
- Contributor and community trust cost.
- Complex to explain and enforce.

### Option F — Proprietary / all rights reserved

**Advantages**

- Maximum control.
- Compatible with a paid-product or dual-licensing strategy.
- No obligation to accept contributions.

**Disadvantages**

- The public repository creates expectations that are not met.
- Community contributions are legally awkward.
- Distro packaging and many integrations are impossible.
- Contradicts the vision's "open to inspection" direction.

### Option G — Dual MIT OR Apache-2.0

**Advantages**

- Maximum compatibility and contributor familiarity (the Rust convention).
- Users can choose the terms that fit their policy.
- Includes the Apache patent grant when Apache-2.0 is chosen.

**Disadvantages**

- Two files and slightly more explanation.
- Still permissive; no copyleft protection.
- Some users find dual licensing confusing.

## Decision

**Proposed:** adopt **Apache-2.0** for all first-party source code, effective on
owner approval.

If approved:

- add `LICENSE` (the full Apache-2.0 text);
- add `NOTICE` with copyright and project attribution;
- set `license = "Apache-2.0"` in `src-tauri/Cargo.toml` and
  `"license": "Apache-2.0"` in `package.json`;
- add a short Licence section to `README.md`;
- state that the Lumen name, logo, and visual identity are **not** granted by the
  code licence (a separate trademark policy may follow);
- accept contributions under the **Developer Certificate of Origin (DCO)** with
  inbound = outbound licensing (no CLA for now);
- audit dependencies for licence compatibility before the first tagged release
  under the new licence;
- do not change the licence later without an ADR and the consent of all
  copyright holders (which, without a CLA, includes every contributor).

**Close alternative:** dual `MIT OR Apache-2.0` if the owner prefers maximum
compatibility with the Rust ecosystem. The trade-offs are small; the important
decision is permissive vs. copyleft.

### If the owner's priority is "the project must stay open"

Choose **GPL-3.0-or-later** instead. Apache-2.0 does not prevent a closed fork.
This is the single most important question to answer before approval.

### If the owner's priority is "maximum adoption and distro packaging"

Choose **Apache-2.0** (or MIT/Apache-2.0 dual). This is the proposed default.

### If the owner wants a commercial moat

Choose a source-available licence or proprietary terms, and stop calling the
project open source. This conflicts with the vision's current wording and should
be an explicit vision change.

## Rationale

Apache-2.0 is the best default for a small desktop utility that wants adoption,
packaging, and contributor trust:

- it is unambiguously open source;
- it grants patents explicitly, which protects users and contributors;
- it is accepted by distros, companies, and app platforms;
- it matches the permissive norms of the Rust/Tauri ecosystem;
- it keeps the door open to commercial use without forcing the project to become
  a business.

The main cost — allowing closed forks — is acceptable if the project's goal is
impact rather than control. If that assumption is wrong, GPL-3.0 is the honest
choice and should be selected now, while the project is still single-author.

## Consequences

### Positive

- Clear legal terms for use, modification, and redistribution.
- Contributors know what they grant and what they receive.
- Distro packaging and corporate adoption become possible.
- Patent grant reduces risk for users and contributors.
- The "open source" claim becomes truthful.
- Trademark is explicitly carved out, protecting the project identity.

### Negative

- Closed-source forks are permitted.
- No direct revenue moat from the code.
- Apache-2.0's `NOTICE` and change-notice requirements add minor overhead.
- Without a CLA, future relicensing requires all contributors' consent.
- The project must audit third-party dependency licences.
- A trademark policy is still needed to protect the name.

### Risks

- **The owner actually wanted copyleft.** Apache-2.0 would fail that goal.
  Mitigation: confirm the priority before approval; GPL-3.0 is available.
- **Contributor licence expectations.** Some contributors avoid CLAs; the DCO
  approach is lighter but still requires sign-off.
- **Dependency licence incompatibility.** A future dependency could be
  GPL-only. Mitigation: licence audit in CI and a review checklist.
- **Trademark confusion or misuse.** The code licence does not protect the name.
  Mitigation: trademark policy before 1.0; monitor distribution.
- **Relicensing dead end.** Without a CLA, the project cannot easily move to a
  different licence later. Mitigation: decide carefully now; document the
  constraint.
- **Claiming open source before the licence exists.** Mitigation: do not use the
  term in README or releases until `LICENSE` is present.

## Approval

The owner must reply with one of:

```
APPROVED ADR-007 option A   # Apache-2.0
APPROVED ADR-007 option B   # MIT
APPROVED ADR-007 option C   # GPL-3.0-or-later
APPROVED ADR-007 option G   # MIT OR Apache-2.0
REJECTED ADR-007 — reason...
```

On approval, this ADR's status becomes `APPROVED`, the chosen option is recorded
under "Decision", and the licence files and metadata are added. Until then, no
open-source claim is made.

## Related ADRs

- None yet. The licence choice affects distribution and contribution policy, not
  the runtime architecture.
