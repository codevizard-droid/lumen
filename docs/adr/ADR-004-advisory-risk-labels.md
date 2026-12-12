# ADR-004: Advisory risk labels, never verification claims

Status: PROPOSED
Date: 2026-11-25
Record type: Retrospective (principle) + corrective (v0.2 policy)
Implemented in: v0.1.0–v0.1.1 (partially; see "Implementation status")
Supersedes: —
Superseded by: —

## Context

Lumen aggregates results from sources it does not control. Users may download and
run executable files. The app has no antivirus engine, no signature database, no
reputation backend, and no ability to inspect file contents before download.

v0.1.x therefore uses a heuristic:

- a list of "dangerous" extensions;
- a distinction between attributed sources (GitHub, Archive.org) and unattributed
  ones (Web, Torrent);
- three labels: `safe`, `caution`, `danger`;
- a confirmation dialog for `danger`.

The current implementation has serious inconsistencies:

| Source | Current logic | Problem |
|---|---|---|
| GitHub | Risk assessed on the repository name and HTML URL, **before** the release asset is resolved. | A repo whose latest release is an `.exe` is usually labelled `safe`. |
| Archive.org | Hardcoded `safe`. | The resolved file can be an executable or a disk image. |
| Web | `danger` if the direct file URL has a dangerous extension; otherwise `safe`. | Direct file links are Community sources; risk still depends on the final artifact. |
| Torrent | Hardcoded `caution`. | A torrent containing an `.exe` is only `caution`, bypassing the modal. |

The UI used to render `safe` as **"Verified source"**, even though nothing was
verified. That contradicted the project's honesty principle and has been corrected
to **"No known warnings"**.

This ADR records the risk principle. Source trust is a separate classification:
`Official`, `Verified`, and `Community` (ADR-008). A `Verified` distributor can
still deliver a dangerous executable, so trust never replaces the risk label.

## Goals

- Reduce accidental execution of dangerous files.
- Never claim more assurance than the project can prove.
- Make every label explainable in one sentence.
- Keep the model local, offline, and privacy-preserving.
- Apply friction proportional to risk, without blocking the user.
- Enforce the policy in the backend, not only in the UI.
- Remain testable and localisable.

## Options Considered

### Option A — No labels

**Advantages**

- Completely honest: the app makes no safety claim.
- No false positives, no warning fatigue, no maintenance.
- Zero risk of users trusting a label.

**Disadvantages**

- Provides no help at the moment of decision.
- Users may assume an official-looking result is safe.
- Fails the product's "honest safety" value by omission.

### Option B — Binary "verified" / "unverified"

**Advantages**

- Simple to understand.
- Strong signal if "verified" means something real.

**Disadvantages**

- "Verified" requires an authority, a process, and ongoing maintenance.
- GitHub and Archive do not verify uploads; Lumen cannot either.
- A binary label invites users to treat "unverified" as "probably fine" and
  "verified" as "malware-free".
- Impossible to implement honestly at the current scale.

### Option C — Multi-level advisory heuristic labels (chosen)

**Advantages**

- Actionable without overclaiming.
- Can combine source attribution and file type.
- Friction can be proportional (confirmation only for danger).
- Explainable and testable.
- Works offline and locally.

**Disadvantages**

- Heuristics produce false positives and false negatives.
- Users may ignore repeated warnings.
- Requires careful copy to avoid implying verification.
- Needs re-evaluation after resolution, which the current API does not support.

### Option D — Mandatory reputation/antivirus service

**Advantages**

- Stronger signal for known malware.
- Can catch some threats heuristics miss.

**Disadvantages**

- Requires network, API keys, and a privacy decision (hash or file upload).
- Contradicts offline/local-first defaults if mandatory.
- False positives and vendor dependence.
- Still not a guarantee; "clean" today can be malicious tomorrow.
- Adds cost, rate limits, and a new failure mode.

### Option E — Sandbox/execute isolation

**Advantages**

- The strongest protection: run unknown files in a restricted environment.

**Disadvantages**

- Out of scope for a downloader; the OS is responsible for execution.
- Platform-specific and complex.
- Encourages a false sense of safety.

## Decision

Use **multi-level advisory labels**. They describe **known warnings**, not safety.

### Source classes

- **Attributed** — the source exposes a publisher identity or structured item
  metadata: GitHub repository owner, Archive.org item. This does **not** mean the
  publisher is trusted.
- **Unattributed** — an open web page or a torrent index entry with no verified
  publisher identity.

### Artifact classes

- **Executable/installer/script** — `.exe`, `.msi`, `.bat`, `.cmd`, `.ps1`,
  `.scr`, `.vbs`, `.jar`, `.app`, `.dmg`, `.pkg`, `.appimage`, `.deb`, `.rpm`,
  `.apk`, `.bin`, `.iso`, and similar.
- **Non-executable** — documents, media, source archives, plain data.
- **Unknown** — no reliable filename or content type.

### Target matrix (v0.2)

| Source class | Non-executable | Executable/installer/script | Unknown |
|---|---|---|---|
| Attributed | `safe` — "No known warnings" | `caution` — "Check the publisher" | `caution` |
| Unattributed | `caution` — "Unknown publisher" | `danger` — "Potentially unsafe" | `danger` |

Rules:

1. **`safe` means "no known warning from current heuristics".** It never means
   malware-free, verified, or endorsed.
2. **Never use "verified", "trusted", or "virus-free"** unless a specific check
   actually happened and the UI names it (for example "SHA-256 matches the
   publisher's checksum").
3. **Evaluate at the last responsible moment.** The search-result label is
   provisional. When a resolver selects a concrete artifact, recompute risk from
   the final URL/filename and use the **maximum** of the provisional and final
   risk. The backend must enforce the effective label before starting a download.
4. **Danger requires explicit confirmation.** No default action, no auto-open, no
   auto-execute. A "download anyway" decision is per-artifact and not remembered.
5. **Backend enforcement.** A dangerous artifact must not be downloadable by
   calling `start_download` directly; the command must require an explicit
   confirmation flag or reject the request. UI-only checks are not a security
   boundary.
6. **Explain the label.** A tooltip or details view states which source class and
   artifact class produced it.
7. **No silent content inspection or uploads.** Future reputation checks are
   opt-in and disclosed (see the verification policy ADR queue).

### Implementation status (v0.1.0–v0.1.1)

The principle is partially implemented, but the target matrix is **not**:

- `safe` was rendered as "Verified source"; corrected in v0.2 (`riskLabels.safe`
  is now "No known warnings");
- GitHub risk is assessed before resolution;
- Archive is hardcoded `safe`;
- Torrent is hardcoded `caution`;
- the backend does not enforce danger;
- the resolver returns only a URL string, not enough metadata for re-evaluation.

These are tracked as TRUST-101 and TRUST-102 in the [roadmap](../ROADMAP.md).
They must not be treated as "already decided and done".

## Rationale

The only defensible claim a local heuristic can make is: "based on the source and
file type, we see no known warning." Anything stronger requires verification the
project does not have. A multi-level model gives users useful information while
keeping the claim honest, and it lets the UI apply friction where it matters
without treating every download as hostile.

Enforcing the policy in the backend is essential. If risk is only a React state
check, a compromised or buggy frontend can bypass it. The resolver and downloader
are privileged; they must own the final decision.

## Consequences

### Positive

- Labels are actionable and defensible.
- Dangerous artifacts always produce friction.
- The wording can be tested and audited.
- The model works offline and preserves privacy.
- A clear path to real verification (hashes/signatures) without changing the
  vocabulary.

### Negative

- More results will be `caution`, which may cause warning fatigue.
- The resolver must return richer metadata (final URL, filename, content type),
  not just a string.
- The backend needs a confirmation mechanism and tests.
- Some legitimate files (for example a GitHub `.exe`) will require an extra step.
- The UI must be reworked to avoid green "verified" imagery.

### Risks

- **False negatives.** Heuristics miss malicious non-executables, double
  extensions, archives containing malware, and malicious GitHub repositories.
  Mitigation: conservative defaults, no auto-execution, future hashes/signatures,
  and clear copy.
- **False positives / warning fatigue.** Users may click through. Mitigation:
  reserve `danger` for the highest-risk combination and explain the reason.
- **Label spoofing.** A malicious filename can imitate a safe extension.
  Mitigation: evaluate the final URL and content type, not only the display
  title; show the actual filename.
- **Legal exposure.** A label could be read as an endorsement. Mitigation: the
  copy explicitly disclaims verification; no "safe" promise in marketing.
- **Backend bypass.** A direct command invocation could skip the modal.
  Mitigation: enforce in Rust and test it.
- **Privacy drift.** Reputation services could leak downloads. Mitigation:
  opt-in, hash-first, no silent uploads.

### Revisit triggers

- A real verification source becomes available (publisher checksums, signatures,
  a privacy-preserving reputation API).
- The false-positive rate makes the labels useless.
- The product adds execution or preview of untrusted content.
- A legal review requires different wording or defaults.

## Related ADRs

- [ADR-008](ADR-008-file-first-trust-levels.md) — resolution and source trust determine the final artifact.
- [ADR-005](ADR-005-federated-providers.md) — source classes come from providers.
- [ADR-006](ADR-006-http-only-downloads.md) — the downloader must enforce the final label.
- Future verification policy ADR (not yet written).
