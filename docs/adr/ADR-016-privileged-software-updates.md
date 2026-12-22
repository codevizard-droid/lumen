# ADR-016: Privileged software updates from the app

Status: APPROVED
Date: 2026-12-22
Record type: Prospective
Implemented in: unreleased `main` (next release v0.1.8)
Supersedes: —
Superseded by: —

## Context

The Updates section reports available package updates and shows the command that
would update each package, but the user still has to copy the command into a
terminal. On Linux most package-manager commands need root: `sudo pacman -S`,
`sudo apt install --only-upgrade`, `sudo dnf upgrade`, `sudo zypper update`,
`sudo snap refresh`. The owner asked for updates to run inside Lumen with a
progress bar, collapsible details, and no terminal round-trip.

Running privileged commands from a desktop app creates a new execution surface.
The owner explicitly chose the safest storage model in the 2026-12-22 design
review: **ask for the administrator password each time and never store it**.
There is no saved password, no keyring entry, no `sudoers` rule and no
passwordless helper.

## Goals

- Run package-manager updates from the Updates view, one package or all
  visible packages, without leaving the app.
- Stream output into a collapsible details log and show step progress.
- Never persist or log the administrator password.
- Keep the existing read-only update detection (`updates.rs`) and command
  generation intact; the command shown for copying stays meaningful.
- Work on Linux package managers and on Windows (`winget` needs no elevation).

Non-goals:

- Automatic background upgrades or unattended reboots.
- Saving the password in the OS keyring or configuration.
- Replacing the distribution's package manager or running arbitrary shell
  snippets typed by the user.
- Privileged driver installation, which stays on ADR-014.

## Options Considered

### Option A — Ask for the password per operation, never store it (chosen)

**Advantages**

- The password exists only in the modal input and in the memory of the
  running operation; it is dropped as soon as the command finishes.
- No additional secrets at rest, no keyring dependency, no `sudoers` changes.
- Works with a standard `sudo` installation.

**Disadvantages**

- The user types the password once per update batch.
- The app must pipe the password to `sudo -S` over stdin, which is different
  from a terminal prompt.
- AUR helpers (`yay`, `paru`) may still need their own sudo interaction.

### Option B — Store the password in the OS keyring

**Advantages**

- No repeated prompts.

**Disadvantages**

- Adds a Secret Service / keyring dependency and a stored privileged secret.
- Owner rejected this option for now.

### Option C — `pkexec` / polkit prompt per command

**Advantages**

- No password passes through the app.
- Uses the desktop's native authentication agent.

**Disadvantages**

- A graphical polkit agent is not guaranteed on every desktop/session.
- Per-package commands would repeatedly open system dialogs.
- Harder to keep output and progress inside the app.

## Decision

Implement Option A:

- The Updates view has **Update** on each row and **Update all** for the
  current list. Both open a modal dialog.
- If any command in the batch starts with `sudo`, the dialog asks for the
  administrator password with a masked input and an explicit note that the
  password is not saved. Otherwise the dialog only asks for confirmation.
- On confirm, `lumen-core::updates::run_update_command` executes the commands
  sequentially with non-interactive flags (for example `pacman --noconfirm`,
  `apt -y`, `dnf -y`, `zypper --non-interactive`, `flatpak -y`,
  `winget --silent --accept-package-agreements --accept-source-agreements`).
- For `sudo`, the program is started as `sudo -S -p "" <program> <args>`; the
  password is written once to stdin followed by a newline and the handle is
  closed. It is never written to logs, state files or error messages.
- Output lines from stdout/stderr are streamed into a collapsible details log
  in the dialog (bounded in memory, e.g. 500 lines). Progress is shown as
  completed steps / total steps plus an animated bar while a command runs.
- Closing is blocked while commands are running. When the run finishes, the
  update list is refreshed and the dialog reports success or failure.
- The password is held only by the modal component and by the running async
  task; it is not part of `AppState`.

## Rationale

This matches the owner's choice and keeps the security model simple: no new
stored secret and no system configuration changes. `sudo -S` with explicit
argv (no shell string) avoids shell injection and works with the standard
package managers already detected by `updates.rs`. The trade-off — typing the
password per batch and potential AUR helper quirks — is visible and
recoverable (the log shows the failure).

## Consequences

### Positive

- Package updates run in-app with progress and logs.
- No privileged secret at rest and no new OS integration dependency.
- Reuses the existing update detection and command list.

### Negative

- AUR helpers that spawn their own `sudo` may still fail without a terminal;
  this is reported in the log.
- Long updates keep the dialog open until completion (no background run).

### Risks

- **Password exposure in memory or logs.** Mitigate by never storing it in
  state, never printing it, and passing it only to the child's stdin.
- **Wrong password.** `sudo` returns non-zero; the dialog shows the failure and
  lets the user retry.
- **Partial batch failure.** Stop at the first failed command, keep the
  completed count in the log, and refresh the update list so remaining items
  stay visible.

## Related ADRs

- ADR-012 — Minisign auto-update for Lumen itself (separate from OS packages).
- ADR-014 — privileged driver installation (keeps its existing confirmation
  flow).
