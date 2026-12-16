# ADR-014: Privileged driver installation from the driver centre

Status: APPROVED
Date: 2026-12-16
Record type: Retrospective
Implemented in: v0.1.6
Amends: [ADR-013](ADR-013-linux-driver-source.md) — lifts its
"no automatic installation" non-goal for Linux
Supersedes: —
Superseded by: —

## Context

ADR-013 gives the driver centre a real package and a command the user runs
manually. The owner's 2026-12-01 decision is that installation must be part of
the app: a driver package is hundreds of megabytes, and copying the command,
finding the file, and running it in the right directory is friction that the app
can remove.

Installing a driver is not an ordinary download. It:

- requires **root** — the package manager writes to `/usr`, rebuilds kernel
  modules, and changes the boot configuration;
- changes the running system, and for NVIDIA usually requires a reboot;
- must run through the distribution's package manager, never by unpacking files
  by hand.

Three constraints shape the design:

1. **The webview is not a trusted principal.** CSP is still disabled (SEC-101),
   so a compromised frontend must not be able to turn the install command into a
   general root shell.
2. **The artifact must be current.** A package URL resolved minutes ago can be
   superseded; installing an old driver is worse than asking the user to retry.
   The owner's instruction: the downloaded driver is installed, and keeping it
   current is Lumen's job.
3. **Elevation must be visible and consented.** A driver install is a system
   change; it cannot happen silently or be remembered.

The reference machine (Omarchy) has `polkit` and `pkexec` but **no polkit
authentication agent** running, so `pkexec` cannot prompt there. The terminal
fallback is therefore the working path on that desktop today, not a theoretical
edge case.

Windows needs UAC and `pnputil`/`expand`, and cannot be tested on this machine.
It is deferred to the roadmap, not rejected.

## Goals

- One action in the driver centre installs the driver it resolved.
- The frontend cannot choose the package, the path, or the command.
- Re-resolve the package immediately before installing, so what is installed is
  what a fresh search would return now.
- Ask for explicit confirmation naming the package, version, source, and exact
  command.
- Elevate through polkit (`pkexec`) without a terminal, and fall back to a
  terminal when no polkit agent is available.
- Execute a fixed argv per distribution family; never a shell string built from
  UI input.
- Show the installer output and an honest failure; never auto-reboot.
- Keep command construction pure and testable on every platform.

Non-goals:

- silent or background installs, auto-update, or auto-reboot;
- a general "run as root" capability for arbitrary commands;
- installing packages that Lumen did not resolve itself;
- Windows and macOS installation (Windows is a roadmap item);
- removing or downgrading an existing driver.

## Options Considered

### Option A — Install the downloaded file through pkexec, terminal fallback (chosen)

**Advantages**

- The user gets the package the app showed, and the package manager still
  resolves dependencies and records the transaction.
- `pkexec` gives a graphical authentication prompt on desktops that have a
  polkit agent; the terminal fallback covers the rest.
- The command is a fixed argv per family, so the privileged surface stays small.
- The artifact is a file Lumen downloaded and can validate.

**Disadvantages**

- `pkexec` needs a polkit agent; without one the experience degrades to a
  terminal.
- The package manager can still fail (missing kernel headers, locked database,
  disk space), and the app must surface that.
- A root package manager started from a webview-triggered command is a real
  privilege boundary to defend.

### Option B — Install by package name from the repository

**Advantages**

- Simplest and freshest: `pacman -S nvidia-…`, `apt install nvidia-driver`,
  `dnf install akmod-nvidia`; the package manager owns resolution and signatures.

**Disadvantages**

- The downloaded artifact is not what gets installed, which contradicts the
  owner's instruction and makes the download step pointless.
- The displayed version can differ from the installed one, which the UI would
  have to explain.
- For Fedora the rpmfusion repository may not be enabled, so the name is not
  resolvable even though the metadata was readable.

### Option C — Open a terminal with the command pre-filled

**Advantages**

- Maximum transparency: the user sees the command and the full output.
- No privileged API in the app at all.

**Disadvantages**

- Still manual: the user must press Enter and type a password.
- Terminal detection and argument differences are their own failure mode.
- It does not satisfy "automate installation".

Kept as the fallback of Option A, not as the primary path.

### Option D — A privileged helper service with a narrow polkit policy

**Advantages**

- The strongest long-term design: a small root helper with a defined interface,
  independent of the desktop's terminal and agent.

**Disadvantages**

- A new installed component, its own packaging, signing, and update path.
- Disproportionate for a downloader at this stage.
- Still needs the same confirmation and validation rules.

Recorded as the likely successor if the app grows more system actions.

### Option E — Keep installation manual

**Advantages**

- No new execution surface, no root code path.

**Disadvantages**

- The owner has decided otherwise; the friction is the problem being solved.

## Decision

Add two commands, `prepare_driver_install` and `install_driver`, implemented for
Linux. The frontend passes only the hardware id (or the id of a completed driver
download that carries it). The backend owns everything else:

1. **Re-resolve.** Run the same resolution as `search_drivers` for that hardware
   id. If the resolved URL matches a completed download, or a package an earlier
   session left in the download folder (tasks and `driver_hardware_id` are
   persisted in SQLite, ADR-009), use
   that file; otherwise download the fresh package through the existing download
   engine (visible in the drawer) and wait for it to complete.
2. **Validate.** The file must be the one the backend resolved, must live inside
   the app's download directory, and must still exist. The frontend cannot pass a
   path.
3. **Confirm.** A separate `prepare_driver_install` resolves the package and
   returns a plan (package, version, source, file name, family, command, whether
   it is already downloaded). The UI shows it and warns that this changes the
   system as root and may require a reboot. There is no "don't ask again". The
   confirmation passes the plan's URL back to `install_driver`; if a fresh
   resolution produces a different URL, the install is refused and the user must
   review the new version.
4. **Elevate.** Run a fixed argv with `pkexec`:

   | Family | Command |
   |---|---|
   | Arch | `pkexec pacman -U --noconfirm <absolute path>` |
   | Debian | `pkexec env DEBIAN_FRONTEND=noninteractive apt-get install -y <absolute path>` |
   | Fedora | `pkexec dnf install -y <absolute path>` |

   Arguments are passed as an argv array. No `sh -c`, no string interpolation of
   paths or UI input.
5. **Fallback.** Probe for a running polkit authentication agent. If none is
   present, go straight to the terminal. If one is present, try `pkexec` and fall
   back when it reports that it cannot authenticate (a user-cancelled prompt is
   not a fallback trigger). The fallback writes a small script that runs the same
   package-manager argv with `sudo` — the terminal can prompt on the TTY — then
   prints the exit status and waits for Enter, and opens it in the first
   available terminal (`$TERMINAL`, `xdg-terminal-exec`, foot, alacritty, kitty,
   wezterm, ghostty, gnome-terminal, konsole, xfce4-terminal). If no terminal
   exists, return the command so the UI can show and copy it. The script records
   the package manager's exit code in a temporary file before the pause, because
   some terminals detach immediately and their own exit status says nothing about
   the install.
6. **Report.** Stream `pkexec`'s output to the UI. For the terminal fallback the
   output stays in the terminal; the UI shows the command and the recorded exit
   status. On success, say that the system changed and that a reboot loads the
   new kernel module. On failure, show the error and keep the downloaded file.
   Never reboot automatically.
7. **Serialize.** Only one install runs at a time; a second request is refused
   while the first is active.

The package keeps the `caution` risk label (ADR-004). The confirmation is
additional friction for a privileged action, not a claim that the package is
safe.

Windows and macOS are out of scope for this ADR. Windows installation (UAC,
`expand`, `pnputil /add-driver … /install`) is recorded in the
[roadmap](../ROADMAP.md) as future work and will need its own record when it is
designed.

## Rationale

The owner wants the downloaded driver installed, and Lumen to keep it current.
That combination means the backend must re-resolve and then install the file it
resolved — which is exactly what Option A does. Option B would be technically
simpler but installs something other than the downloaded artifact, contradicting
the instruction and making the download step decorative.

`pkexec` with a terminal fallback gives the best desktop experience without
inventing a privileged service. Restricting the privileged surface to a fixed
argv per family, chosen by the backend from the detected distribution, is what
makes it defensible: the webview can request "install the driver for this
hardware id", and nothing more.

Re-resolving immediately before install is the part that satisfies "currency is
Lumen's job": a stale URL is never installed, because the resolution and the
install happen in one backend operation.

## Consequences

### Positive

- The driver centre becomes a complete path: find, download, install, reboot.
- The user never copies a command or guesses the file location.
- What is installed is what was shown, and it was resolved seconds earlier.
- The privileged surface is three fixed commands, not a shell.
- The install output is visible, so failures are diagnosable.

### Negative

- The app now has a root code path, which it did not have before.
- `pkexec` and polkit behaviour varies across desktops; the fallback adds code.
- Installation can take minutes (DKMS builds), so the UI needs a long-running
  state and must not look frozen.
- Package-manager failures are now the app's responsibility to explain.

### Risks

- **Privilege escalation through the frontend.** If the webview is compromised,
  it can ask for a root prompt. Mitigation: the backend re-resolves and validates
  the artifact, the command is fixed per family, there is no shell, and the user
  must confirm each install. The disabled CSP (SEC-101) makes this more important,
  not less.
- **Installing the wrong file.** Mitigation: the path comes from the backend's
  own resolution, must be inside the download directory, and must match the
  resolved file name; the UI never supplies it.
- **Partial or failed install.** Mitigation: rely on the package manager's
  transaction, show its output, keep the file, and never report success without a
  zero exit status.
- **Reboot not performed.** Mitigation: say explicitly that a reboot is required
  for kernel modules; do not claim the driver is active.
- **DKMS without kernel headers.** Mitigation: surface the compiler error and
  the package manager's message instead of a generic failure.
- **Locked package database.** Mitigation: show the error and let the user retry;
  no automatic retry loop.
- **Missing polkit agent.** Observed on the reference Omarchy machine. Mitigation:
  detect the absence and use the terminal directly; suggest installing a polkit
  agent in the docs rather than failing.
- **Concurrent installs.** Mitigation: one install at a time, enforced in the
  backend.

### Revisit triggers

- A privileged helper service becomes worthwhile (Option D).
- Windows installation is designed.
- The app gains other system-changing actions that should share one confirmation
  and elevation model.
- Polkit policy on target desktops proves unreliable enough that a helper is
  cheaper than the terminal fallback.

## Related ADRs

- [ADR-013](ADR-013-linux-driver-source.md) — where the package comes from; this
  ADR amends its "no automatic installation" non-goal.
- [ADR-004](ADR-004-advisory-risk-labels.md) — the package stays `caution`; the
  install confirmation is separate from the risk label.
- [ADR-010](ADR-010-embedded-bittorrent.md) — supersedes ADR-006; the package is
  fetched and completed by the download engine before installation starts.
- [ADR-009](ADR-009-sqlite-persistence.md) — download tasks and
  `driver_hardware_id` provenance are persisted locally; only the running
  install state is kept in memory.
