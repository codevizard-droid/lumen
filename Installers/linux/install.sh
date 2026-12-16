#!/usr/bin/env bash
set -euo pipefail

APP_NAME="Lumen"
BIN_NAME="lumen"
VERSION="0.1.5"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"

echo "Installing ${APP_NAME} ${VERSION} for user ${USER}..."

mkdir -p "${BIN_DIR}" "${APP_DIR}" "${ICON_DIR}"

# Priority 1: standalone binary (recommended, smallest, works everywhere)
# Priority 2: AppImage (portable)
# Priority 3: raw binary named 'lumen' (legacy)
BINARY="$(find "${SCRIPT_DIR}" -maxdepth 1 -name 'lumen' -type f -executable -print -quit 2>/dev/null || true)"
APPIMAGE="$(find "${SCRIPT_DIR}" -maxdepth 1 -iname '*.AppImage' -print -quit 2>/dev/null || true)"

if [ -n "${BINARY}" ]; then
  install -m 755 "${BINARY}" "${BIN_DIR}/${BIN_NAME}"
  EXEC="${BIN_DIR}/${BIN_NAME}"
  echo "Using standalone binary: ${BINARY}"
elif [ -n "${APPIMAGE}" ]; then
  install -m 755 "${APPIMAGE}" "${BIN_DIR}/${BIN_NAME}.AppImage"
  EXEC="${BIN_DIR}/${BIN_NAME}.AppImage"
  echo "Using AppImage: ${APPIMAGE}"
else
  echo "No standalone binary or AppImage found in ${SCRIPT_DIR}." >&2
  echo "Available files:" >&2
  ls -la "${SCRIPT_DIR}" >&2
  echo "" >&2
  echo "For system packages:" >&2
  echo "  Debian/Ubuntu: sudo apt install ./lumen_${VERSION}_amd64.deb" >&2
  echo "  Fedora/RHEL:   sudo dnf install ./Lumen-${VERSION}-1.x86_64.rpm" >&2
  exit 1
fi

ICON_LINE=""
if [ -f "${SCRIPT_DIR}/${BIN_NAME}.svg" ]; then
  install -m 644 "${SCRIPT_DIR}/${BIN_NAME}.svg" "${ICON_DIR}/${BIN_NAME}.svg"
  ICON_LINE="Icon=${ICON_DIR}/${BIN_NAME}.svg"
fi

cat > "${APP_DIR}/${BIN_NAME}.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=${APP_NAME}
GenericName=File search and download
Comment=Find files and download them without a browser
Exec=${EXEC} %U
${ICON_LINE}
Terminal=false
Categories=Network;FileTransfer;
Keywords=search;download;files;apps;media;
StartupNotify=true
EOF

chmod 644 "${APP_DIR}/${BIN_NAME}.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APP_DIR}" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Installed:"
echo "  Application:   ${EXEC}"
echo "  Desktop entry: ${APP_DIR}/${BIN_NAME}.desktop"
if [ -n "${ICON_LINE}" ]; then
  echo "  Icon:          ${ICON_DIR}/${BIN_NAME}.svg"
fi
echo
echo "Launch Lumen from your application menu, or run:"
echo "  ${EXEC}"
echo
echo "To uninstall:"
echo "  ./uninstall.sh            # у цій же теці"
echo "  # або вручну:"
echo "  rm -f ${EXEC} ${APP_DIR}/${BIN_NAME}.desktop ${ICON_DIR}/${BIN_NAME}.svg"
echo "  rm -rf ~/.local/share/com.lumen.search"
