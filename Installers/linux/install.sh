#!/usr/bin/env bash
set -euo pipefail

APP_NAME="Lumen"
BIN_NAME="lumen"
VERSION="0.1.0"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"

echo "Installing ${APP_NAME} ${VERSION} for user ${USER}..."

mkdir -p "${BIN_DIR}" "${APP_DIR}" "${ICON_DIR}"

install -m 755 "${SCRIPT_DIR}/${BIN_NAME}" "${BIN_DIR}/${BIN_NAME}"
install -m 644 "${SCRIPT_DIR}/${BIN_NAME}.svg" "${ICON_DIR}/${BIN_NAME}.svg"

cat > "${APP_DIR}/${BIN_NAME}.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=${APP_NAME}
GenericName=Universal Search
Comment=Search and download apps, documents, media, and torrents
Exec=${BIN_DIR}/${BIN_NAME} %U
Icon=${ICON_DIR}/${BIN_NAME}.svg
Terminal=false
Categories=Network;FileTransfer;
Keywords=search;download;torrent;apps;media;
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
echo "  Binary:        ${BIN_DIR}/${BIN_NAME}"
echo "  Desktop entry: ${APP_DIR}/${BIN_NAME}.desktop"
echo "  Icon:          ${ICON_DIR}/${BIN_NAME}.svg"
echo
echo "Launch Lumen from your application menu, or run:"
echo "  ${BIN_DIR}/${BIN_NAME}"
echo
echo "To uninstall:"
echo "  rm -f ${BIN_DIR}/${BIN_NAME} ${APP_DIR}/${BIN_NAME}.desktop ${ICON_DIR}/${BIN_NAME}.svg"
