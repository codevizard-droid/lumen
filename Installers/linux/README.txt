Lumen 0.1.1 — file-first search & download
===========================================

Lumen finds files, not websites. Search for an app, document or media file and
Lumen shows a few tiles; each tile lists the available sources ranked by trust
(Official, Verified, Community). Downloads happen inside the app.

CONTENTS
--------
  Lumen_0.1.1_amd64.AppImage   Portable build (no installation needed)
  lumen_0.1.1_amd64.deb        Debian / Ubuntu package
  install.sh                   User-level installer for the AppImage
  lumen.svg                    Application icon
  README.txt                   This file

INSTALL
-------
Debian / Ubuntu:

  sudo apt install ./lumen_0.1.1_amd64.deb

Portable AppImage:

  chmod +x Lumen_0.1.1_amd64.AppImage
  ./Lumen_0.1.1_amd64.AppImage

Or install the AppImage for the current user (adds a menu entry):

  ./install.sh

This installs:

  ~/.local/bin/lumen.AppImage
  ~/.local/share/applications/lumen.desktop
  ~/.local/share/icons/hicolor/scalable/apps/lumen.svg

UNINSTALL
---------
  rm -f ~/.local/bin/lumen.AppImage \
        ~/.local/share/applications/lumen.desktop \
        ~/.local/share/icons/hicolor/scalable/apps/lumen.svg

NOTES
-----
- Requires webkit2gtk-4.1 and GTK3.
- Downloads are saved to ~/Downloads/Lumen.
- No browser is opened: only the file is downloaded.
