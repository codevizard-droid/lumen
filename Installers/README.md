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
| `linux/Lumen-0.1.0-linux-x86_64.tar.gz` | Universal installer archive (tar.gz + install.sh) |
| `linux/Lumen-0.1.0-linux-x86_64.tar.gz.sha256` | SHA-256 checksum |
| `linux/Lumen_0.1.0_amd64.deb` | Debian / Ubuntu package |
| `linux/Lumen_0.1.0_amd64.AppImage` | Portable single-file build (double-click) |
| `linux/install.sh` | User-level installer script |
| `linux/lumen.svg` | Application icon |
| `linux/README.txt` | End-user instructions |

> Built binaries (`*.tar.gz`, `*.deb`, `*.AppImage`, the raw `lumen` binary) are
> **not** tracked in git — they are attached to GitHub Releases by CI.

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

| File | Description |
| --- | --- |
| `windows/Lumen_0.1.0_x64-setup.exe` | NSIS installer (recommended) |
| `windows/Lumen_0.1.0_x64_en-US.msi` | MSI package (managed deployment) |
| `windows/build-windows.ps1` | Local build script |
| `windows/sign-windows.ps1` | Authenticode signing helper |
| `windows/README.md` | Build & signing details |

Built on `windows-latest` by GitHub Actions — Tauri cannot cross-compile these
reliably from Linux.

- Local build: `Installers/windows/build-windows.ps1`
- CI build: `.github/workflows/build.yml` (artifacts + GitHub Release on tags)
- Details: `Installers/windows/README.md`
- Downloads go to `%USERPROFILE%\Downloads\Lumen` (the OS Downloads folder, no hardcoded paths)

## Checksums

Always verify a downloaded archive before running it:

```bash
sha256sum -c <file>.sha256
```
