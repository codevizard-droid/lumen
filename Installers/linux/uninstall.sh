#!/usr/bin/env bash
set -euo pipefail

APP_NAME="Lumen"
BIN_NAME="lumen"

# 1. Видалення бінарних файлів та Desktop-інтеграції
echo "Видалення бінарних файлів та Desktop-інтеграції..."
rm -f "${HOME}/.local/bin/${BIN_NAME}" \
      "${HOME}/.local/bin/${BIN_NAME}.AppImage" \
      "${HOME}/.local/share/applications/${BIN_NAME}.desktop" \
      "${HOME}/.local/share/icons/hicolor/scalable/apps/${BIN_NAME}.svg"

# 2. Видалення даних застосунку (база даних, кеш, тощо)
IDENTIFIER="com.lumen.search"
echo "Видалення даних користувача (~/.local/share/${IDENTIFIER})..."
rm -rf "${HOME}/.local/share/${IDENTIFIER}"

echo "Lumen успішно видалено."
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${HOME}/.local/share/applications" >/dev/null 2>&1 || true
fi
