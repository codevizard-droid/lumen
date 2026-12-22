#!/usr/bin/env bash
# Build the Linux release assets for Lumen (native Slint app, no Tauri/Node).
#
# Outputs under dist-release/linux/:
#   Lumen_v<version>_linux_x86_64.tar.gz      standalone binary + scripts
#   appimage-out/Lumen_<version>_amd64.AppImage (+ .sig)
#   updater-out/lumen-linux-x86_64 (+ .sig)   raw binary for self-update
#
# Signing uses the existing Minisign update key from
# TAURI_SIGNING_PRIVATE_KEY / TAURI_SIGNING_PRIVATE_KEY_PASSWORD (the same
# GitHub Secrets used by 0.1.x). Pass --no-sign for a local unsigned build.
# AppImage packaging needs APPIMAGETOOL pointing at appimagetool (or
# appimagetool on PATH); pass --skip-appimage to skip it.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${VERSION:-$(sed -n 's/^version = "\([^"]*\)"/\1/p' "${ROOT}/crates/lumen-app/Cargo.toml" | head -n1)}"
NO_SIGN=0
SKIP_APPIMAGE=0

for arg in "$@"; do
  case "$arg" in
    --no-sign) NO_SIGN=1 ;;
    --skip-appimage) SKIP_APPIMAGE=1 ;;
    -h|--help)
      sed -n '2,14p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

if [ -z "$VERSION" ]; then
  echo "Could not determine version from crates/lumen-app/Cargo.toml" >&2
  exit 1
fi

export PATH="${HOME}/.cargo/bin:${PATH}"
OUT="${ROOT}/dist-release/linux"
BIN="${ROOT}/crates/lumen-app/target/release/lumen"

echo "==> Building Lumen ${VERSION} (release)"
cargo build --release --manifest-path "${ROOT}/crates/lumen-app/Cargo.toml"

rm -rf "${OUT}"
mkdir -p "${OUT}/release" "${OUT}/updater-out" "${OUT}/appimage-out"

cp "${BIN}" "${OUT}/updater-out/lumen-linux-x86_64"
chmod 755 "${OUT}/updater-out/lumen-linux-x86_64"

cp "${ROOT}/Installers/linux/README.txt" \
   "${ROOT}/Installers/linux/install.sh" \
   "${ROOT}/Installers/linux/uninstall.sh" \
   "${ROOT}/Installers/linux/lumen.svg" \
   "${ROOT}/LICENSE" \
   "${ROOT}/NOTICE" \
   "${ROOT}/TRADEMARK.md" \
   "${ROOT}/THIRD_PARTY_NOTICES.md" \
   "${OUT}/release/"
cp -r "${ROOT}/licenses" "${OUT}/release/licenses"
cp "${BIN}" "${OUT}/release/lumen"
chmod 755 "${OUT}/release/lumen" "${OUT}/release/install.sh" "${OUT}/release/uninstall.sh"
tar -czf "${OUT}/Lumen_v${VERSION}_linux_x86_64.tar.gz" -C "${OUT}/release" .
echo "==> Built ${OUT}/Lumen_v${VERSION}_linux_x86_64.tar.gz"

if [ "$SKIP_APPIMAGE" -eq 0 ]; then
  APPIMAGETOOL="${APPIMAGETOOL:-$(command -v appimagetool || true)}"
  if [ -z "$APPIMAGETOOL" ] || [ ! -x "$APPIMAGETOOL" ]; then
    echo "appimagetool not found; set APPIMAGETOOL or pass --skip-appimage" >&2
    exit 1
  fi
  APPDIR="${OUT}/Lumen.AppDir"
  mkdir -p "${APPDIR}"
  cp "${BIN}" "${APPDIR}/lumen"
  chmod 755 "${APPDIR}/lumen"
  cat > "${APPDIR}/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/lumen" "$@"
APPRUN
  chmod 755 "${APPDIR}/AppRun"
  cat > "${APPDIR}/lumen.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Lumen
GenericName=File search and download
Comment=Find files and download them without a browser
Exec=lumen %U
Icon=lumen
Terminal=false
Categories=Network;FileTransfer;
Keywords=search;download;files;apps;media;
StartupNotify=true
DESKTOP
  cp "${ROOT}/Installers/linux/lumen.svg" "${APPDIR}/lumen.svg"
  mkdir -p "${APPDIR}/usr/share/doc/lumen"
  cp "${ROOT}/LICENSE" "${ROOT}/NOTICE" "${ROOT}/TRADEMARK.md" \
     "${ROOT}/THIRD_PARTY_NOTICES.md" "${APPDIR}/usr/share/doc/lumen/"
  cp -r "${ROOT}/licenses" "${APPDIR}/usr/share/doc/lumen/licenses"
  # AppImage needs an ELF or AppRun; appimagetool may require FUSE, so callers
  # can wrap it with --appimage-extract-and-run via APPIMAGETOOL if needed.
  ARCH=x86_64 "${APPIMAGETOOL}" --no-appstream "${APPDIR}" \
    "${OUT}/appimage-out/Lumen_${VERSION}_amd64.AppImage"
  echo "==> Built ${OUT}/appimage-out/Lumen_${VERSION}_amd64.AppImage"
fi

if [ "$NO_SIGN" -eq 0 ]; then
  if [ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ] && [ -z "${LUMEN_SIGNING_PRIVATE_KEY:-}" ]; then
    echo "TAURI_SIGNING_PRIVATE_KEY is not set; pass --no-sign for an unsigned build" >&2
    exit 1
  fi
  FILES=("${OUT}/updater-out/lumen-linux-x86_64")
  if [ "$SKIP_APPIMAGE" -eq 0 ]; then
    FILES+=("${OUT}/appimage-out/Lumen_${VERSION}_amd64.AppImage")
  fi
  cargo run --quiet --release --manifest-path "${ROOT}/crates/lumen-sign/Cargo.toml" -- \
    "${VERSION}" "${FILES[@]}"
fi
