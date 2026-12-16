# Lumen — інсталятори

Інсталятори Lumen для кожної платформи. Зібрані файли не зберігаються в git —
їх додає до GitHub Releases CI.

```
Installers/
├── linux/      інструкції, install.sh, uninstall.sh, іконка
├── windows/    скрипти збірки та підписування NSIS
└── README.md   цей файл
```

## Linux

Основний спосіб встановлення — автономний бінарний файл `lumen` в архіві
`.tar.gz` разом зі скриптом `install.sh`.

| Файл | Опис |
| --- | --- |
| `Lumen_v<версія>_linux_x86_64.tar.gz` | Містить бінарний файл `lumen`, `install.sh`, `uninstall.sh`, `lumen.svg` та `README.txt` |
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

## Windows

| Файл | Опис |
| --- | --- |
| `Lumen_<версія>_x64-setup.exe` | Інсталятор NSIS (єдиний формат для Windows) |
| `*.exe.sig` | Підпис Minisign для автооновлення |
| `windows/build-release.ps1` | Скрипт релізної збірки |
| `windows/build-windows.ps1` | Скрипт локальної збірки |
| `windows/sign-windows.ps1` | Допоміжний скрипт підпису Authenticode (необов'язково) |
| `windows/README.md` | Деталі збірки та підписування |

MSI (WiX) більше не збирається й не публікується.

Windows-інсталятори збираються на `windows-latest` через GitHub Actions (Tauri
не кросплатформно збирає їх з Linux).

- Локальна збірка: `Installers/windows/build-release.ps1`
- Збірка в CI: `.github/workflows/build.yml` (артефакти та GitHub Release на
  тегах `v*`)
- Деталі: [`windows/README.md`](windows/README.md)
- Завантаження зберігаються в `%USERPROFILE%\Downloads\Lumen`

## Автооновлення

Реліз містить `latest.json` і `.sig`-підписи Minisign. Застосунок перевіряє
оновлення під час запуску та в Налаштуваннях. GitHub Releases download URL не
приймає авторизацію: поки репозиторій приватний, `latest.json` повертає 404 і
автооновлення недоступне. Воно запрацює після відкриття репозиторію або
публікації активів у публічному дзеркалі (див.
[`windows/README.md`](windows/README.md)). Деталі рішення —
[`docs/adr/ADR-012-minisign-auto-update.md`](../docs/adr/ADR-012-minisign-auto-update.md).

## Контрольні суми

Перед запуском завантаженого архіву завжди перевіряйте його:

```bash
sha256sum -c SHA256SUMS.txt
```
