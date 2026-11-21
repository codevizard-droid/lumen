# Lumen — Installers

Prebuilt installers for Lumen 0.1.0, grouped by platform.

```
Installers/
├── linux/      Linux installer (tar.gz + install.sh)
├── windows/    Windows installers (.exe / .msi) — built by CI
└── README.md   This file
```

## Linux

| File | Description |
| --- | --- |
| `linux/Lumen-0.1.0-linux-x86_64.tar.gz` | Distributable installer archive |
| `linux/Lumen-0.1.0-linux-x86_64.tar.gz.sha256` | SHA-256 checksum |
| `linux/install.sh` | User-level installer script |
| `linux/lumen.svg` | Application icon |
| `linux/README.txt` | End-user instructions |

Install:

```bash
cd Installers/linux
sha256sum -c Lumen-0.1.0-linux-x86_64.tar.gz.sha256
tar -xzf Lumen-0.1.0-linux-x86_64.tar.gz
cd Lumen-0.1.0 && ./install.sh
```

The script installs into `~/.local` (no root required) and registers a
`.desktop` entry, so Lumen appears in the application menu.

Uninstall:

```bash
rm -f ~/.local/bin/lumen \
      ~/.local/share/applications/lumen.desktop \
      ~/.local/share/icons/hicolor/scalable/apps/lumen.svg
```

## Windows

The `.exe` (NSIS) and `.msi` installers are produced on a Windows machine or by
GitHub Actions — they cannot be cross-compiled reliably from Linux.

- Local build: `Installers/windows/build-windows.ps1`
- CI build: `.github/workflows/build.yml` (artifacts + GitHub Release on tags)
- Details: `Installers/windows/README.md`

Expected output:

```
src-tauri/target/release/bundle/nsis/Lumen_0.1.0_x64-setup.exe
src-tauri/target/release/bundle/msi/Lumen_0.1.0_x64_en-US.msi
```

Copy them into `Installers/windows/` after a build.

## Checksums

Always verify a downloaded archive before running it:

```bash
sha256sum -c <file>.sha256
```
