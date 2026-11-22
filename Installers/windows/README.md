# Lumen — Windows installers

Tauri produces two Windows installers:

| Format | File | Notes |
| --- | --- | --- |
| NSIS | `Lumen_0.1.0_x64-setup.exe` | Recommended. Start Menu + optional desktop shortcut, per-user install. |
| MSI | `Lumen_0.1.0_x64_en-US.msi` | For managed / enterprise deployment (WiX). |

Both are created by the Tauri bundler. They cannot be cross-compiled from
Linux, so build them on Windows or let GitHub Actions do it.

## Option A — GitHub Actions (recommended)

Push a tag and CI builds both platforms:

```bash
git tag v0.1.0
git push origin v0.1.0
```

The workflow `.github/workflows/build.yml` uploads artifacts and, on a `v*`
tag, attaches the installers to a GitHub Release where anyone can download
them without an account.

You can also trigger it manually: **Actions → Build installers → Run workflow**.

Download the `lumen-windows` artifact and copy `*.exe` / `*.msi` here.

## Option B — Local Windows build

Prerequisites:

1. **Rust** — https://rustup.rs (`stable-x86_64-pc-windows-msvc`)
2. **Node.js 20+** — https://nodejs.org
3. **Microsoft C++ Build Tools** — “Desktop development with C++” workload
4. **WebView2** — preinstalled on Windows 10/11; the installer bootstraps it otherwise

Then, from the repository root:

```powershell
# PowerShell
Set-ExecutionPolicy -Scope Process Bypass
.\Installers\windows\build-windows.ps1
```

Or manually:

```powershell
npm ci
npm run tauri build -- --bundles nsis,msi
```

Output:

```
src-tauri\target\release\bundle\nsis\Lumen_0.1.0_x64-setup.exe
src-tauri\target\release\bundle\msi\Lumen_0.1.0_x64_en-US.msi
```

## Code signing — what it is and why it matters

**Signing** attaches a cryptographic signature (Authenticode) to the `.exe` /
`.msi`. It proves the file was produced by you and has not been modified.

Without a signature, Windows SmartScreen shows *“Windows protected your PC”*
and requires an extra “More info → Run anyway” click. With a signature and
enough download reputation, that warning disappears.

Signing the file is technically easy (one `signtool` command). The hard part is
**obtaining a certificate**:

| Option | Cost | Notes |
| --- | --- | --- |
| OV certificate (DigiCert, Sectigo, SSL.com…) | ~$200–400 / year | Requires identity verification; SmartScreen reputation builds over time. |
| EV certificate (hardware token / cloud HSM) | ~$300–600 / year | Immediate SmartScreen trust; token or cloud signing required. |
| **Azure Trusted Signing** | ~$10 / month | Cheapest modern option; identity-verified, cloud-based, no token. |
| Self-signed certificate | Free | **Does not help** — Windows still warns; useful only for internal testing. |

**Recommendation:** ship unsigned first. Add Azure Trusted Signing later when
there are real users. The build pipeline is already prepared for it.

## Signing a build

Once you have a certificate (`cert.pfx` + password), run:

```powershell
$env:LUMEN_CERT_PATH = "C:\keys\lumen.pfx"
$env:LUMEN_CERT_PASSWORD = "…"
.\Installers\windows\sign-windows.ps1 -Path .\src-tauri\target\release\bundle\nsis\Lumen_0.1.0_x64-setup.exe
```

The script also accepts an already-installed certificate by thumbprint
(`-Thumbprint`), which is how EV tokens usually work.

For CI, add repository secrets and uncomment the signing step in
`.github/workflows/build.yml`:

- `WINDOWS_CERTIFICATE` — base64 of `cert.pfx`
- `WINDOWS_CERTIFICATE_PASSWORD` — its password

## Notes

- Downloads are saved to `%USERPROFILE%\Downloads\Lumen` by default (the OS Downloads folder plus a `Lumen` subfolder).
- The same binary works on Windows 10 and 11 (x64).
- ARM64 builds need `--target aarch64-pc-windows-msvc` plus the ARM64 Rust
  toolchain; not configured yet.
- If the system drive is low on space, point the Rust build cache elsewhere —
  the script picks it up automatically:

  ```powershell
  $env:CARGO_TARGET_DIR = "D:\LumenBuild\target"
  .\Installers\windows\build-windows.ps1
  ```

- The build script calls `npm.cmd` when available, so it also works when the
  PowerShell execution policy is `Restricted` (the default).
