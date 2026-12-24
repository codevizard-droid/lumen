# Lumen — інсталятори

Інсталятори Lumen для кожної платформи. Зібрані файли не зберігаються в git —
їх додає до GitHub Releases CI. Lumen 0.1.9 — нативний застосунок на
Rust + Slint, тому для збірки не потрібні Node, Tauri, WebKitGTK чи WebView2.

```
Installers/
├── linux/      інструкції, install.sh, uninstall.sh, іконка
├── windows/    NSIS-скрипт і скрипти збірки та підписування
└── README.md   цей файл
```

## Linux

Основний спосіб встановлення — автономний бінарний файл `lumen` в архіві
`.tar.gz` разом зі скриптом `install.sh`.

| Файл | Опис |
| --- | --- |
| `Lumen_v<версія>_linux_x86_64.tar.gz` | Містить бінарний файл `lumen`, `install.sh`, `uninstall.sh`, `lumen.svg`, `README.txt`, `LICENSE`, `NOTICE`, `TRADEMARK.md`, `THIRD_PARTY_NOTICES.md` і `licenses/` |
| `Lumen_<версія>_amd64.AppImage` + `.sig` | Портативний AppImage (окремий файл у релізі) і підпис Minisign |
| `lumen-linux-x86_64` + `.sig` | Сирий автономний бінарник для автооновлення `tar.gz`-варіанта |
| `latest.json` | Маніфест автооновлення Lumen (генерується з реальних `.sig`) |

```bash
tar -xzf Lumen_v<версія>_linux_x86_64.tar.gz

# Встановлення для поточного користувача в ~/.local (без root):
./install.sh

# Або ручний запуск бінарного файлу:
./lumen
```

`install.sh` встановлює `lumen` у `~/.local/bin`, створює `.desktop`-запис і
додає іконку, тож Lumen з'являється в меню застосунків.

Видалення:

```bash
./uninstall.sh
```

Інші формати (`.deb`, `.rpm`) не плануються; з додаткових форматів є лише
AppImage.

Локальна збірка Linux-активів (tar.gz, AppImage, сирий бінарник):

```bash
# без підпису, для перевірки:
APPIMAGETOOL=/path/to/appimagetool scripts/build-linux-release.sh --no-sign
# з ключем Minisign (як у CI):
TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.config/lumen/updater/lumen.key)" \
TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.config/lumen/updater/lumen.key.password)" \
APPIMAGETOOL=/path/to/appimagetool scripts/build-linux-release.sh
```

Результат — у `dist-release/linux/`. AppImage збирається `appimagetool`
(можна використати `APPIMAGE_EXTRACT_AND_RUN=1`, якщо немає FUSE).

## Windows

| Файл | Опис |
| --- | --- |
| `Lumen_<версія>_x64-setup.exe` | Інсталятор NSIS (єдиний формат для Windows) |
| `*.exe.sig` | Підпис Minisign для автооновлення |
| `windows/lumen.nsi` | NSIS-скрипт інсталятора |
| `windows/build-release.ps1` | Скрипт релізної збірки |
| `windows/build-windows.ps1` | Скрипт локальної збірки |
| `windows/sign-windows.ps1` | Допоміжний скрипт підпису Authenticode (необов'язково) |
| `windows/README.md` | Деталі збірки та підписування |

MSI (WiX) більше не збирається й не публікується.

Windows-інсталятор збирається на `windows-latest` через GitHub Actions
(`makensis` + `cargo build --release`). Локально потрібні Rust (MSVC) і NSIS.

- Локальна збірка: `Installers/windows/build-release.ps1`
- Збірка в CI: `.github/workflows/build.yml` (артефакти та GitHub Release на
  тегах `v*`)
- Деталі: [`windows/README.md`](windows/README.md)
- Завантаження зберігаються в `%USERPROFILE%\Downloads\Lumen`

## Автооновлення

Реліз містить `latest.json` і `.sig`-підписи Minisign. Застосунок перевіряє
оновлення під час запуску та в Налаштуваннях. Підписи створює
`crates/lumen-sign` тим самим ключем і у тому самому форматі, що й
`tauri signer` у 0.1.6, тому 0.1.6 може оновитися до 0.1.7, а 0.1.7 — до
0.1.9. GitHub Releases
download URL не приймає авторизацію: поки репозиторій приватний,
`latest.json` повертає 404 і автооновлення недоступне. Воно запрацює після
відкриття репозиторію або публікації активів у публічному дзеркалі (див.
[`windows/README.md`](windows/README.md)). Деталі рішення —
[`docs/adr/ADR-012-minisign-auto-update.md`](../docs/adr/ADR-012-minisign-auto-update.md).

## Ліцензія та бренд

Код Lumen ліцензовано під GNU AGPL-3.0-or-later (`LICENSE`); форки мають
залишатися під AGPL і надавати вихідний код. Назва Lumen, логотип та іконка
не ліцензуються для форків (`TRADEMARK.md`). Сторонні компоненти й тексти
ліцензій — у `THIRD_PARTY_NOTICES.md`, `NOTICE` та `licenses/`. Linux-архів і
AppImage містять ці файли; Windows-інсталятор показує сторінку ліцензії та
встановлює їх у `$INSTDIR\licenses`.

## Контрольні суми

Перед запуском завантаженого архіву завжди перевіряйте його:

```bash
sha256sum -c SHA256SUMS.txt
```
