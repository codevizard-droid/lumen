Lumen 0.1.0 — Universal Search & Download
==========================================

Linux installer (user-level, no root required).

CONTENTS
--------
  lumen          Standalone application binary
  lumen.svg      Application icon
  install.sh     Installer script
  README.txt     This file

INSTALL
-------
Open a terminal in this folder and run:

  ./install.sh

This installs:

  ~/.local/bin/lumen
  ~/.local/share/applications/lumen.desktop
  ~/.local/share/icons/hicolor/scalable/apps/lumen.svg

After installation, Lumen appears in your application menu (Walker, rofi,
GNOME, KDE, etc.) and can be launched from there.

You can also run it directly:

  ~/.local/bin/lumen

UNINSTALL
---------
  rm -f ~/.local/bin/lumen \
        ~/.local/share/applications/lumen.desktop \
        ~/.local/share/icons/hicolor/scalable/apps/lumen.svg

NOTES
-----
- Requires webkit2gtk-4.1 and GTK3 (present on Omarchy/Arch by default).
- Downloads are saved to ~/Work/lumen/downloads by default.
- This is a user-level install; no system packages are modified.
