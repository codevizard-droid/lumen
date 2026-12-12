Lumen 0.1.2 — file-first search & download
===========================================

Lumen finds files, not websites. Search for an app, document or media file and
Lumen shows a few tiles; each tile lists the available sources ranked by trust
(Official, Verified, Community). Downloads happen inside the app.

CONTENTS
--------
  lumen                        **Recommended** — standalone binary (≈21 MB, just works)
  Lumen_0.1.2_amd64.AppImage   Portable AppImage (if built)
  lumen_0.1.2_amd64.deb        Debian / Ubuntu package
  Lumen-0.1.2-1.x86_64.rpm     Fedora / RHEL / openSUSE package
  install.sh                   User-level installer (for lumen binary or AppImage)
  lumen.svg                    Application icon
  README.txt                   This file

INSTALL (Choose ONE)
-------------------

🟢 **Option 1: Standalone binary (recommended, works on ALL distros including Arch)**

  ./install.sh

  This installs the `lumen` binary to ~/.local/bin, creates a menu entry, and
  adds the icon. No root, no dependencies except webkit2gtk-4.1 + GTK3
  (already on most desktops).

  Or manually:

  mkdir -p ~/.local/bin
  cp lumen ~/.local/bin/
  # Optional: add menu entry
  ./install.sh  # runs the desktop integration part only

🟡 **Option 2: Debian / Ubuntu (.deb)**

  sudo apt install ./lumen_0.1.2_amd64.deb

🟡 **Option 3: Fedora / RHEL / openSUSE (.rpm)**

  sudo dnf install ./Lumen-0.1.2-1.x86_64.rpm
  # or: sudo zypper install ./Lumen-0.1.2-1.x86_64.rpm

🟡 **Option 4: AppImage (portable)**

  chmod +x Lumen_0.1.2_amd64.AppImage
  ./Lumen_0.1.2_amd64.AppImage

  Or install for user menu:

  ./install.sh  # auto-detects AppImage

UNINSTALL
---------

# If installed via install.sh (Option 1 or 4):
  rm -f ~/.local/bin/lumen ~/.local/bin/lumen.AppImage \
        ~/.local/share/applications/lumen.desktop \
        ~/.local/share/icons/hicolor/scalable/apps/lumen.svg

# If installed via .deb:
  sudo apt remove lumen

# If installed via .rpm:
  sudo dnf remove lumen

NOTES
-----
- Requires webkit2gtk-4.1 and GTK3 (standard on GNOME, KDE, XFCE, etc.).
- Downloads are saved to ~/Downloads/Lumen.
- No browser is opened: only the file is downloaded.
- The standalone `lumen` binary is fully self-contained (statically linked
  except WebKitGTK/GLib system libs).
