# Lumen — release installers

Tauri produces the platform installers. The release page publishes them
without bumping the app version:

| Platform | Files | Notes |
| --- | --- | --- |
| Windows | `Lumen_0.1.1_x64-setup.exe` | NSIS. Start Menu + optional desktop shortcut, per-user install. |
| Windows | `Lumen_0.1.1_x64_en-US.msi` | WiX. For managed / enterprise deployment. |
| Linux | `Lumen_0.1.1_linux_x86_64.tar.gz` | Archive with the AppImage, the `.deb`, `install.sh` and the README. |

Windows installers cannot be cross-compiled from Linux, so build them on
Windows or let GitHub Actions do it.

## Option A — GitHub Actions (recommended)

Push a tag and CI builds both platforms:

```bash
git tag v0.1.1
git push origin v0.1.1
```

The workflow `.github/workflows/build.yml` uploads artifacts and, on a `v*`
tag, attaches the installers to a GitHub Release where anyone can download
them without an account. The release tag carries the version, but the assets
are the same file names as above: to re-publish a build without raising the
version, delete the existing assets on the release and re-run the workflow,
then re-upload the new files under the old names.

You can also trigger it manually: **Actions → Build installers → Run workflow**.

To rebuild the same version in place, move the existing tag to the new commit
and force-push it; CI then replaces the release assets under the same names:

```bash
git tag -f -a v0.1.1 -m "Lumen 0.1.1"
git push --force origin v0.1.1
```

## Option B — Local build

Prerequisites:

1. **Rust** — https://rustup.rs (`stable-x86_64-pc-windows-msvc`)
2. **Node.js 20+** — https://nodejs.org
3. **Microsoft C++ Build Tools** — “Desktop development with C++” workload
4. **WebView2** — preinstalled on Windows 10/11; the installer bootstraps it otherwise

### Windows

From the repository root:

```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\Installers\windows\build-release.ps1
```

This runs `npm ci`, the Rust tests, builds the NSIS and MSI bundles, copies
the current version into `Installers\windows\` (removing files of any older
version) and writes `SHA256SUMS.txt`. `build-windows.ps1` builds the same
bundles but only prints their checksums.

Output:

```
Installers\windows\Lumen_0.1.1_x64-setup.exe
Installers\windows\Lumen_0.1.1_x64_en-US.msi
Installers\windows\SHA256SUMS.txt
```

### Linux

Linux bundles must be built on Linux (or by GitHub Actions). From a Linux
checkout:

```bash
npm ci
(cd src-tauri && cargo test --lib)
npm run tauri build -- --bundles appimage,deb

mkdir -p release
cp src-tauri/target/release/bundle/appimage/*.AppImage release/
cp src-tauri/target/release/bundle/deb/*.deb release/
cp Installers/linux/README.txt Installers/linux/install.sh Installers/linux/lumen.svg release/
tar -czf Lumen_0.1.1_linux_x86_64.tar.gz -C release .
```

Output: `Lumen_0.1.1_linux_x86_64.tar.gz` containing the AppImage, the `.deb`,
`install.sh`, the icon and `README.txt`. The CI workflow runs exactly these
steps and uploads only the archive.

## Replacing an existing release

1. Bump nothing: keep the version in `package.json`, `src-tauri/tauri.conf.json`
   and `src-tauri/Cargo.toml` as it is.
2. Build with the scripts above.
3. Install the fresh `.exe` (or turn the new build into a release) and verify
   the change in the app.
4. Only then remove the old assets from the GitHub release and upload the new
   `.exe`, `.msi`, `*.tar.gz` and `SHA256SUMS.txt`.

## Code signing — what it is and why it matters
