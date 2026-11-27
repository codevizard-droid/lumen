# Lumen — Installers

Prebuilt installers for Lumen 0.1.1, grouped by platform.

```
Installers/
├── linux/      Linux release archive (AppImage + .deb) and install.sh
├── windows/    Windows installers (.exe / .msi) — built by CI
└── README.md   This file
```

## Linux

The release asset is a single archive:

| File | Description |
| --- | --- |
| `Lumen_0.1.1_linux_x86_64.tar.gz` | Contains `Lumen_0.1.1_amd64.AppImage`, `lumen_0.1.1_amd64.deb`, `install.sh`, icon and README |

```bash
tar -xzf Lumen_0.1.1_linux_x86_64.tar.gz

# Debian / Ubuntu
sudo apt install ./lumen_0.1.1_amd64.deb

# Portable AppImage
chmod +x Lumen_0.1.1_amd64.AppImage && ./Lumen_0.1.1_amd64.AppImage

# Or install the AppImage for the current user (adds a menu entry)
./install.sh
```

`install.sh` installs into `~/.local` (no root required) and registers a
`.desktop` entry, so Lumen appears in the application menu.

Uninstall:

```bash
rm -f ~/.local/bin/lumen.AppImage \
      ~/.local/share/applications/lumen.desktop \
      ~/.local/share/icons/hicolor/scalable/apps/lumen.svg
```

> Built binaries (`*.tar.gz`, `*.deb`, `*.AppImage`, the raw `lumen` binary) are
> **not** tracked in git — they are attached to GitHub Releases by CI.

## Windows

| File | Description |
| --- | --- |
| `windows/Lumen_0.1.1_x64-setup.exe` | NSIS installer (recommended) |
| `windows/Lumen_0.1.1_x64_en-US.msi` | MSI package (managed deployment) |
| `windows/build-release.ps1` | Release build script |
| `windows/build-windows.ps1` | Local build script |
| `windows/sign-windows.ps1` | Authenticode signing helper |
| `windows/README.md` | Build & signing details |

Built on `windows-latest` by GitHub Actions — Tauri cannot cross-compile these
reliably from Linux.

- Local build: `Installers/windows/build-release.ps1`
- CI build: `.github/workflows/build.yml` (artifacts + GitHub Release on tags)
- Details: `Installers/windows/README.md`
- Downloads go to `%USERPROFILE%\Downloads\Lumen` (the OS Downloads folder, no hardcoded paths)

## Checksums

Always verify a downloaded archive before running it:

```bash
sha256sum -c SHA256SUMS.txt
```
