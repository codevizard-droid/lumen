# Lumen — універсальний пошук і завантаження файлів

Lumen — швидкий кросплатформний настільний застосунок для пошуку програм,
документів і медіафайлів з багатьох джерел із завантаженням прямо всередині
застосунку. Це **file-first** пошук: результати — це кілька плиток файлів, а не
список вебсайтів.

Побудований на **Rust + Tauri 2** з інтерфейсом на **React + Tailwind CSS**:
темна пастельна тема та плавні анімації.

## Можливості

- **File-first результати** — результати групуються в плитки за назвою файлу
  (основний продукт, схожі продукти, розширення, форки). Відкриття плитки
  показує всі доступні джерела для цього файлу.
- **Кілька завантажень на плитку** — активи релізів GitHub перелічуються
  окремо (Windows, macOS, Linux), а записи вендорів і Winget містять 64- та
  32-бітні інсталятори. Драйвери, символи, контрольні суми та допоміжні
  компоненти відфільтровуються.
- **Ранжування джерел за довірою** — джерела впорядковуються як `Офіційне`,
  `Перевірене`, потім `Спільнота`, зі зірочковим рейтингом для відображення.
  Якщо офіційного джерела немає, плитка повідомляє про це й показує доступні
  альтернативи.
- **Без переходу в браузер** — Lumen ніколи не відкриває результат пошуку в
  браузері. Веб-пошук використовується лише для пошуку прямих посилань на
  файли; HTML-сторінки відкидаються.
- **Багатоджерельний пошук** — 17 зареєстрованих провайдерів: офіційний
  каталог вендорів, GitHub, Archive.org, менеджери пакетів (Scoop,
  Chocolatey), Snapcraft, Microsoft Store, PyPI, npm, crates.io, SourceForge,
  FossHub, FileHippo, Softpedia, Winget, Flathub, торент-індекс і веб-пошук
  прямих файлів.
- **Ранжування за релевантністю** — нечітке зіставлення назви та покриття
  ключових слів без зовнішнього ШІ.
- **Менеджер завантажень** — HTTP/HTTPS-завантаження з живим прогресом,
  швидкістю, паузою, продовженням і скасуванням із підтвердженням; черга з
  обмеженням одночасних завантажень; завершені записи можна видалити зі
  списку.
- **Відновлення завантажень** — перервані завантаження продовжуються з
  наявних даних (`.part`).
- **Розумне визначення (resolving)** — результати GitHub перетворюються на
  найновіший відповідний файл платформи; Winget читає маніфести
  `microsoft/winget-pkgs` і повертає прямі URL інсталяторів; Flathub віддає
  `.flatpakref`; результати Archive.org — найбільший файл елемента.
- **Мітки ризику** — виділяють потенційно небезпечні виконувані файли й
  неофіційні джерела. Ризик відокремлений від рівня довіри джерела.
- **Пряме завантаження** — файли зберігаються до системної теки завантажень
  (`Downloads/Lumen` на Windows і Linux) без виходу із застосунку. Вбудований
  антивірусний сканер перевіряє завантажені файли.
- **Локальна історія та налаштування** — SQLite (SQLx-міграції) зберігає
  історію пошуку, завдання завантажень і торентів, кеш антивірусної перевірки
  та налаштування; активні завантаження відновлюються після перезапуску,
  налаштування можна експортувати й імпортувати як JSON.
- **Центр драйверів** — платформні джерела драйверів: на Windows пошук за
  ID обладнання (HWID) у Microsoft Update Catalog, на Linux — пакети з
  репозиторіїв дистрибутива (Arch, Debian/Ubuntu, Fedora). Сканування
  пристроїв показує поточні версії й дає змогу перевірити оновлення для
  кожного пристрою. На Linux пакет драйвера можна встановити прямо із
  застосунку після явного підтвердження через pkexec або термінал.
- **Виявлення оновлень програм** — вкладка «Оновлення» перевіряє доступні
  оновлення встановлених пакетів через системні менеджери (pacman /
  checkupdates і AUR, APT, DNF, Zypper, Flatpak, Snap на Linux; Winget на
  Windows), показує поточну й доступну версії, джерело та команду оновлення
  для копіювання. Нічого не встановлюється автоматично.
- **Інвентар програм** — вкладка «Встановлені» показує список програм і
  пакетів у системі: pacman і AUR, DPKG, RPM, Flatpak, Snap на Linux та
  записи Uninstall-реєстру Windows (назва, версія, видавець, розташування
  встановлення). Є пошук, фільтр за джерелом і посторінковий показ.
- **Вбудований BitTorrent-клієнт** (`librqbit`) — завантаження торентів за
  магнет-посиланням усередині застосунку.
- **Підтримка мов** — інтерфейс англійською, українською та російською; мова
  перемикається в Налаштуваннях.
- **Автооновлення Lumen** — перевірка нового релізу під час запуску та
  вручну в Налаштуваннях, завантаження з прогресом, перевірка підпису
  Minisign (з прив'язкою до версії) і перезапуск; маніфест `latest.json`
  публікується в GitHub Releases.

## Технологічний стек

| Рівень | Технологія |
| --- | --- |
| Бекенд | Rust, Tauri 2, Tokio, Reqwest |
| Пошук | GitHub API, Archive.org API, Winget (маніфести `winget-pkgs`), Flathub API, PyPI, npm, crates.io, Snapcraft, Microsoft Store, SourceForge, FossHub, FileHippo, Softpedia, Scoop, Chocolatey, Torrent (librqbit), прямі файли з мережі |
| Фронтенд | React 19, TypeScript, Tailwind CSS 4, Framer Motion, Lucide |
| База даних | SQLite + SQLx-міграції (історія пошуку, завдання завантажень і торентів, кеш антивірусу, налаштування) |
| Антивірус | Вбудований сканер завантажених файлів (зокрема Windows Defender на Windows) |
| Оновлення програм | Системні менеджери пакетів: pacman / checkupdates + AUR, APT, DNF, Zypper, Flatpak, Snap, Winget |
| Інвентар програм | Пакети pacman/AUR, DPKG, RPM, Flatpak, Snap і Uninstall-реєстр Windows |
| Оновлення Lumen | `tauri-plugin-updater` + Minisign + `latest.json` |
| Пакування | Linux: автономний бінарний файл у `.tar.gz` + `install.sh`, окремо AppImage; Windows: лише NSIS `.exe` через GitHub Actions |

## Розробка

### Передумови

- Rust (через [rustup](https://rustup.rs)) — на Windows використовуйте
  інструментарій `stable-x86_64-pc-windows-msvc`
- Node.js 20+
- Linux: `webkit2gtk-4.1`, `gtk3`, `libayatana-appindicator3` (вимоги Tauri),
  `patchelf` (для пакування AppImage)
- Windows: **Microsoft C++ Build Tools** («Desktop development with C++») і
  **WebView2** (є у Windows 10/11)

### Запуск

```bash
npm install
npm run tauri dev
```

У Windows PowerShell, якщо `npm.ps1` заблоковано політикою виконання,
використовуйте `npm.cmd run tauri dev`.

### Тестування

```bash
# ядро без Tauri: пошук, резолвер, завантажувач, драйвери, оновлення
(cd crates/lumen-core && cargo test --lib)
# тонкий Tauri-адаптер (команди/події для React)
(cd src-tauri && cargo test --lib)
# нативний Slint-застосунок (хелпери UI/пошуку)
(cd crates/lumen-app && cargo test)
# живі мережеві тести ядра
(cd crates/lumen-core && cargo test --lib -- --ignored)
```

### Збірка

CI збирає підписані активи оновлення: `createUpdaterArtifacts` створює
поруч з інсталяторами файли `.sig`. Для повної локальної збірки з підписами
потрібен приватний ключ Minisign у змінних середовища (не комітьте його):

```bash
export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.config/lumen/updater/lumen.key)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.config/lumen/updater/lumen.key.password)"
npm run tauri build
```

Для локальної збірки без підпису (без файлів `.sig`) додайте `--no-sign`:

```bash
npm run tauri build -- --bundles appimage --no-sign
```

Приватний ключ зберігається лише в GitHub Secrets
(`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) і локально
поза репозиторієм; `.gitignore` виключає `*.key`, `*.key.pub`, `*.sec`.
Генерація маніфесту оновлень для релізу: `python3 scripts/generate-latest-json.py`
(її виконує release job після завантаження всіх артефактів).

Інсталятори з’являються в `src-tauri/target/release/bundle/`. На Windows також
можна запустити `Installers/windows/build-windows.ps1`, який перевіряє
інструментарій, запускає тести та збирає NSIS-інсталятор (`--bundles nsis`;
MSI не збирається). Якщо на системному диску не вистачає місця, задайте
`CARGO_TARGET_DIR` на інший диск.

## Структура проєкту

```
lumen/
├── src/                         # фронтенд React
│   ├── components/              # Logo, SearchBar, FileTile, ResultCard, SourceDialog,
│   │                            # DownloadDrawer, SettingsDialog, UpdateDialog,
│   │                            # DriverSearchPanel, SoftwareUpdatesPanel,
│   │                            # SoftwareInventoryPanel, CategoryPills, FilterBar,
│   │                            # RiskDialog, TorrentDetailsDialog,
│   │                            # DriverInstallDialog
│   ├── lib/                     # types, formatting helpers, trust/risk labels, i18n
│   └── App.tsx                  # головний екран і стан
├── crates/lumen-core/            # ядро без залежності від GUI/Tauri (ADR-015, етап 1)
│   ├── src/
│   │   ├── antivirus.rs         # сканер антивірусу завантажених файлів
│   │   ├── db.rs                # SQLite: історія пошуку, завдання, налаштування
│   │   ├── device.rs            # сканер пристроїв (PowerShell / lspci / lsusb)
│   │   ├── downloader.rs        # двигун завантажень, черга, `.part`-продовження
│   │   ├── events.rs            # EventSink — абстракція подій для GUI-адаптерів
│   │   ├── installer.rs         # підготовка й привілейоване встановлення драйверів (pkexec/термінал)
│   │   ├── inventory.rs         # інвентар встановлених програм (пакети Linux, реєстр Windows)
│   │   ├── lib.rs               # Core, спільні операції пошуку/резолву
│   │   ├── models.rs            # SearchResult, FileGroup, TrustLevel, DownloadTask…
│   │   ├── ranking.rs           # нечітка оцінка релевантності
│   │   ├── resolver.rs          # перетворення джерел на прямі посилання файлів
│   │   ├── security.rs          # евристики ризику завантажень
│   │   ├── torrent.rs           # вбудований BitTorrent-клієнт (librqbit)
│   │   ├── updates.rs           # виявлення оновлень програм (pacman/AUR, APT, DNF, Zypper, Flatpak, Snap, Winget)
│   │   └── search/              # трейт SearchProvider + провайдери
│   │       ├── archive.rs        # Archive.org
│   │       ├── cratesio.rs       # crates.io
│   │       ├── driver.rs         # драйвери (Microsoft Update Catalog; Linux-пакети дистрибутивів)
│   │       ├── filehippo.rs      # FileHippo
│   │       ├── flathub.rs        # Flathub (API v2, .flatpakref)
│   │       ├── fosshub.rs        # FossHub
│   │       ├── github.rs         # GitHub
│   │       ├── group.rs          # групування результатів у плитки
│   │       ├── microsoft_store.rs# Microsoft Store
│   │       ├── mod.rs            # реєстрація провайдерів у SearchEngine
│   │       ├── npm.rs            # npm
│   │       ├── official.rs       # офіційний каталог вендорів
│   │       ├── package_manager.rs# Scoop і Chocolatey
│   │       ├── pypi.rs           # PyPI
│   │       ├── snapcraft.rs      # Snapcraft
│   │       ├── softpedia.rs      # Softpedia (HTML + RSS-фід)
│   │       ├── sourceforge.rs    # SourceForge
│   │       ├── torrent.rs        # торент-індекс
│   │       ├── web.rs            # веб-пошук лише прямих файлів
│   │       └── winget.rs         # Winget (маніфести microsoft/winget-pkgs)
│   ├── migrations/              # SQLx-міграції SQLite (download_tasks, torrent_tasks, …)
│   └── Cargo.toml
├── crates/lumen-app/            # нативний застосунок Slint (ADR-015, етап 2; WIP)
│   ├── src/main.rs              # запуск вікна, метадані з lumen-core
│   ├── ui/app.slint             # оболонка: навігація, тема, зірка, i18n, пошук/плитки, діалоги
│   ├── fonts/                   # Noto Sans Regular/Bold (OFL, кирилиця, вбудовані)
│   ├── build.rs                 # компіляція .slint
│   └── Cargo.toml
├── src-tauri/                   # тонкий адаптер Tauri (до етапу 8)
│   ├── src/
│   │   ├── app_updater.rs       # перевірка/встановлення оновлень Lumen (Minisign)
│   │   ├── lib.rs               # команди/події Tauri → lumen-core, налаштування вікна
│   │   └── main.rs
│   ├── tauri.conf.json
│   └── Cargo.toml
├── docs/                        # візія, дорожня карта, ADR
│   ├── ROADMAP.md
│   ├── PROJECT_VISION.md
│   └── adr/                     # архітектурні рішення
├── Installers/
│   ├── linux/                   # інструкції, install.sh, uninstall.sh, іконка
│   └── windows/                 # скрипти збірки NSIS і підписування
├── scripts/
│   └── generate-latest-json.py  # генерація latest.json з .sig для релізу
├── .github/workflows/           # кросплатформна збірка та реліз
└── package.json
```

## Встановлення

### Linux

Основний спосіб — **автономний бінарний файл у `.tar.gz`** (працює на всіх
дистрибутивах, включно з Arch):

1. Завантажте архів `Lumen_v<версія>_linux_x86_64.tar.gz` із GitHub Releases.
2. Розпакуйте його та виконайте `./install.sh` — скрипт встановить `lumen` у
   `~/.local/bin`, створить пункт меню застосунків і додасть іконку. Права
   root не потрібні.
3. Видалення — `./uninstall.sh` або вручну:
   `rm -f ~/.local/bin/lumen ~/.local/share/applications/lumen.desktop`.

Додатковий формат — **AppImage** (окремий файл у релізі, портативний запуск).
Інші формати (`.deb`, `.rpm`) не плануються.

### Windows

Інсталятор NSIS (`.exe`) збирається CI на `windows-latest` і додається до
GitHub Releases. MSI більше не збирається й не публікується; єдиний
Windows-формат — `Lumen_<версія>_x64-setup.exe`. Для локальної збірки див.
[`Installers/windows/README.md`](Installers/windows/README.md).

## Автооновлення Lumen

Lumen перевіряє наявність нової версії під час запуску, а також вручну:
**Налаштування → Оновлення Lumen → Перевірити оновлення**. Якщо реліз
новіший, відкривається вікно з нотатками; кнопка «Оновити та перезапустити»
завантажує відповідний актив із прогресом, перевіряє підпис Minisign і
встановлює його:

- Linux standalone (`tar.gz`, `~/.local/bin/lumen`) → `lumen-linux-x86_64`;
- Linux AppImage → `Lumen_<версія>_amd64.AppImage`;
- Windows NSIS → `Lumen_<версія>_x64-setup.exe`.

Маніфест:
`https://github.com/codevizard-droid/lumen/releases/latest/download/latest.json`.
Його генерує `scripts/generate-latest-json.py` із реальних `.sig`-файлів
релізу. Підписи Minisign лежать поруч з активами (`<файл>.sig`), публічний
ключ — у `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`), увімкнено
`requireSignedVersion` для захисту від підміни версії в маніфесті.
Приватний ключ зберігається лише в GitHub Secrets
(`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) та
локально поза репозиторієм.

> GitHub Releases download URL не приймає авторизацію, тому для роботи
> автооновлення релізи мають бути публічно доступними: публічний репозиторій
> або публічне дзеркало `latest.json` та активів. Для приватного репозиторію
> GitHub повертає 404 на запит плагіна: перевірка під час запуску тихо його
> ігнорує, а ручна перевірка в Налаштуваннях повідомляє про помилку. Жодних
> токенів у застосунку немає — після відкриття репозиторію автооновлення
> запрацює без змін у коді.

## Дорожня карта

### Зараз (виконано)

- [x] Черга завантажень (Download Queue)
- [x] Продовження завантажень (Resume Downloads)
- [x] Двигун довіри джерел — `Офіційне` / `Перевірене` / `Спільнота`
- [x] File-first згруповані результати (плитки, джерела за рівнем довіри)
- [x] Офіційний каталог вендорів (Chrome, Firefox, Telegram, 7-Zip)
- [x] Вбудований BitTorrent-клієнт (`librqbit`) для завантаження торентів за
      магнет-посиланням

### Наступне в черзі (виконано)

- [x] SourceForge провайдер (`Перевірене`)
- [x] Softpedia провайдер (`Перевірене`)
- [x] Winget провайдер (`Офіційне`)
- [x] Flathub провайдер (`Офіційне`)

### Майбутнє

- [x] Виявлення оновлень для сторонніх програм — вкладка «Оновлення»
      (`updates.rs`, `SoftwareUpdatesPanel.tsx`)
- [x] Інвентар програмного забезпечення — вкладка «Встановлені»
      (`inventory.rs`, `SoftwareInventoryPanel.tsx`)
- [x] Автооновлення Lumen — реалізовано через Minisign + `tauri-plugin-updater`:
      перевірка під час запуску та в Налаштуваннях, прогрес, перезапуск,
      `latest.json` і `.sig` у релізі
- [x] Платформний центр драйверів — Microsoft Update Catalog на Windows,
      пакети дистрибутивів (Arch, Debian/Ubuntu, Fedora) на Linux; встановлення
      драйвера на Linux із підтвердженням через pkexec або термінал
      (`search/driver.rs`, `installer.rs`, `DriverInstallDialog.tsx`)
- [x] Збереження черги завантажень і торентів у SQLite, відновлення активних
      завантажень після перезапуску, підтвердження скасування та видалення
      завершених записів (`db.rs`, `migrations/`, `downloader.rs`, `DownloadDrawer.tsx`)

## Примітки

- Провайдери пошуку підключаються через трейт `SearchProvider`; новий провайдер
  реєструється в `crates/lumen-core/src/search/mod.rs`.
- Неавтентифікований GitHub API обмежений 60 запитами на годину.
- Торент-результати підтримуються вбудованим клієнтом `librqbit`.
- Веб-провайдер — лише джерело прямих файлів: ніколи не показує HTML-сторінку
  й не відкриває браузер.
- Виявлення оновлень програм працює лише в режимі читання: Lumen запитує
  менеджери пакетів, показує список і команду оновлення, але не запускає
  встановлення чи оновлення без згоди користувача.
- Автооновлення Lumen перевіряє справжність завантаженого артефакту підписом
  Minisign і версію в trusted comment (`requireSignedVersion`); приватний ключ
  підпису не зберігається в репозиторії.
- Архітектурні рішення описані в [`docs/adr/INDEX.md`](docs/adr/INDEX.md).
