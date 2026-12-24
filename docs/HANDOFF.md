# Lumen — передача справ наступному агенту

Дата: 2026-12-22
Репозиторій: `codevizard-droid/lumen` (наразі **приватний**)

## Поточний стан

- **Реліз 0.1.9 (2026-12-24, CI `51636095046`, тег на коміті `78c59d3`):**
  опубліковано `Lumen_0.1.9_x64-setup.exe` (NSIS), `Lumen_0.1.9_amd64.AppImage`
  (+ `.sig`), `lumen-linux-x86_64` (+ `.sig`),
  `Lumen_v0.1.9_linux_x86_64.tar.gz`, `latest.json` (усі 4 платформи з
  `version:0.1.9`) і `SHA256SUMS.txt`; усі три CI-job успішні (Linux 12m25s,
  Windows 22m25s, release 31s), артефакти workflow видалено (0). Тег `v0.1.8`
  і `v0.1.7` не рухалися. У 0.1.9 увійшли: декларативні рецепти сайтів із
  підписаним Minisign каталогом, провайдери GitLab/Codeberg/AUR/Homebrew
  Cask/AppImageHub, резервний веб-пошук DuckDuckGo → SearXNG → Bing RSS,
  RSS/Atom, нативний екстрактор файлів зі сторінок, категорія «Ігри»,
  опційні `yt-dlp`/`gallery-dl` (шляхи й статус у Налаштуваннях, кнопка
  встановлення `yt-dlp` із SHA-256, плейлисти), багатопотокові
  `Range`-завантаження, кнопка швидкого завантаження й бейджі платформ,
  ADR-017 (Windows-драйвери: дизайн і чисті команди; runtime ще ні).
  `docs/CLI.md` — дизайн майбутнього CLI.
- **Ліцензійний аудит і реліз 0.1.8 (2026-12-22):** перед публікацією
  перевірено ліцензування й виправлено критичні прогалини.
  - `LICENSE` був не офіційним текстом AGPLv3, а скороченим/перефразованим
    варіантом із обірваним останнім абзацом. Замінено дослівним офіційним
    текстом GNU AGPL-3.0 (661 рядок, 34523 байти, sha256 `0d96a4ff…`).
  - `NOTICE` згадував видалені Tauri/React і `package-lock.json`; переписано
    на фактичні компоненти (Slint 1.19 під GPL-3.0-only, Noto Sans OFL 1.1,
    Rust-крейти), URL вихідного коду й посилання на `TRADEMARK.md`.
  - Додано `TRADEMARK.md`: назва Lumen, зірка-логотип, іконки,
    `com.lumen.search`, назви інсталяторів і офіційний канал оновлень не
    ліцензуються для форків; форки мають перейменуватися, змінити іконку й
    application id, залишаючись під AGPL із доступним вихідним кодом.
  - Додано `THIRD_PARTY_NOTICES.md` (генерує
    `scripts/generate-third-party-notices.py` із `cargo metadata`: 877
    крейтів, версія, ліцензія, copyright/автори, репозиторій), `licenses/`
    (18 дослівних текстів ліцензій + README), `crates/lumen-app/fonts/OFL.txt`.
  - Усі 46 файлів `.rs`/`.slint` отримали заголовки
    `Copyright (C) 2024-2026 Lumen Contributors` і
    `SPDX-License-Identifier: AGPL-3.0-or-later`; `spike/slint-ui/Cargo.toml`
    отримав `license`.
  - Пакування: Linux `tar.gz` містить `LICENSE`, `NOTICE`, `TRADEMARK.md`,
    `THIRD_PARTY_NOTICES.md`, `licenses/`; AppImage — у
    `usr/share/doc/lumen/`; NSIS показує сторінку ліцензії, встановлює ці
    файли в `$INSTDIR`/`$INSTDIR\licenses`, виправлено `LegalCopyright`.
  - Діалог «Про Lumen» показує copyright, ліцензію, джерело, оновлений
    перелік сторонніх ліцензій і згадку про `TRADEMARK.md`.
  - Версію піднято до `0.1.8` (Cargo.toml ×3, `ui/app.slint` ×2,
    `install.sh`, workflow, інсталяторські README); тег `v0.1.7` не рухався.
- **UX-редизайн нативної версії (2026-12-22, увійшов у 0.1.8):** власник
  попросив багатшу палітру, компактні таблиці з панелями деталей замість
  довгих списків карток, зрозуміліші результати пошуку зі справжніми
  іконками, корисніший центр драйверів і оновлення програм у застосунку.
  - `crates/lumen-core/src/icons.rs`: витяг хоста з URL, завантаження favicon
    (`https://{host}/favicon.ico`, запасний
    `https://icons.duckduckgo.com/ip3/{host}.ico`), нормалізація до 64×64 PNG
    (`image`), кеш у `<data_dir>/icons/<hash>.png`; помилки тихі, UI показує
    кольоровий гліф категорії.
  - Пошук: `TileCard` з іконкою/бейджем категорії, типом, довірою, рейтингом,
    розміром, джерелом із хостом і описом; `SourceRow` з поясненням різниці
    офіційних / веб- / торент- / пакетних джерел; виправлено дедлок
    `request_group_icons` (виклик під тим самим `Mutex`, що й вставка
    результатів пошуку).
  - Встановлені: компактна таблиця з сортуванням (назва A–Z/Z–A, джерело,
    версія), чіпи джерел, посторінковий показ по 250, панель деталей
    (версія, видавець, ID пакета, розташування, копіювання ID, відкриття
    теки).
  - Драйвери: компактні рядки пристроїв із чіпами класів (усі / дисплей /
    аудіо / мережа / сховище / ввід / інші), панель деталей (виробник,
    статус, версія драйвера, усі HWID, «Знайти драйвер» і копіювання ID);
    прибрано повторювані кнопки пошуку в кожному рядку; компактні картки
    результатів.
  - Оновлення: кнопки «Оновити» / «Оновити все», діалог
    `UpdatesInstallDialog` із паролем адміністратора (`InputType.password`,
    запитується щоразу, не зберігається), прогрес-баром, згортуваним
    журналом виводу, зупинкою на першій помилці та оновленням списку після
    завершення (`lumen-core::updates::run_update_command`).
  - Палітра: глобальний `Palette` (violet/cyan/amber/coral/mint/pink/blue),
    акценти розділів у навігації, чіпах, бейджах, картках і діалогах; м'який
    кольоровий фон; картка «Права адміністратора для оновлень» у
    Налаштуваннях.
  - QA-хуки: `LUMEN_VIEW`, `LUMEN_QA_QUERY`, `LUMEN_QA_OPEN_GROUP`,
    `LUMEN_QA_DRIVER_TAB`, `LUMEN_QA_UPDATES_INSTALL`.
  - ADR-016 (`docs/adr/ADR-016-privileged-software-updates.md`, APPROVED)
    реалізовано; наступний вільний номер ADR — `ADR-017`.
  - Тести: `lumen-core` 102 passed (20 ignored), `lumen-app` 19 passed;
    перевірено скриншотами під Linux (пошук, джерела, драйвери, оновлення,
    встановлені).
- Поточна версія — `0.1.8` (нативний Rust + Slint; UX-редизайн, оновлення
  програм у застосунку за ADR-016, ліцензійний аудит). GitHub Release
  `v0.1.8` опубліковано 2026-12-22 (CI-запуск `51105568834`, тег на коміті
  `5eed21e`): Linux (tar.gz + AppImage), Windows NSIS (`44m50s`) і release job
  успішні; артефакти workflow видалено (`0`). Активи: `Lumen_0.1.8_x64-setup.exe`,
  `Lumen_0.1.8_amd64.AppImage`, `lumen-linux-x86_64`,
  `Lumen_v0.1.8_linux_x86_64.tar.gz`, `.sig` для всіх активів, `latest.json`
  (усі 4 платформи з `version:0.1.8` у trusted comment) і `SHA256SUMS.txt`.
  Той самий ключ Minisign, тому 0.1.7 оновлюється звичайним шляхом. Тег
  `v0.1.7` лишається на `4204d04`.
- GitHub Release `v0.1.7` опубліковано 2026-12-21 (CI-запуск `50884381003`,
  тег на коміті `4204d04`): `Lumen_0.1.7_x64-setup.exe` (NSIS),
  `Lumen_0.1.7_amd64.AppImage`, `lumen-linux-x86_64`,
  `Lumen_v0.1.7_linux_x86_64.tar.gz`, `.sig` для всіх активів, `latest.json`
  (усі 4 платформи з `version:0.1.7` у trusted comment) і `SHA256SUMS.txt`.
  Артефакти workflow видалено (`0`). Перші два запуски впали на Windows:
  `notify-rust` був під Linux-only секцією Cargo.toml (виправлено `234a6bd`)
  і Unix-специфічний тест `file_uri` падав на Windows (обмежено
  `cfg(not(target_os = "windows"))`, `4204d04`); тег `v0.1.7` пересувався
  на виправлення.
- GitHub Release `v0.1.6` опубліковано 2026-12-16; 2026-12-20 активи
  **перезаписано виправленою збіркою** (hotfix, див. нижче).
- Гілка `main` запушена в `origin`.
- **Етап 1 завершено (2026-12-20):** бекенд винесено в
  `crates/lumen-core` без залежності від Tauri (пошук, резолвер, HTTP-
  завантаження, торенти, SQLite-міграції, драйвери, антивірус, оновлення,
  інвентар). `src-tauri` — тонкий адаптер: команди делегують у `Core`,
  події йдуть через `EventSink` (`download-progress`, `download-removed`,
  `torrent-progress`, `driver-install-status/log`), шляхи даних передає
  адаптер. Тести: `lumen-core` 89 passed (20 ignored), `src-tauri`
  2 passed; React-команди мають ті самі імена й аргументи.
- **Етап 2 завершено (2026-12-20):** створено нативний застосунок
  `crates/lumen-app` (Slint 1.19, без WebView/HTML/CSS/JS): вікно 1200×800
  (мін. 960×640), бічна навігація на 7 вкладок (Пошук, Завантаження,
  Драйвери, Оновлення, Встановлені, Історія, Налаштування), пастельна тема,
  логотип-зірка з `Installers/linux/lumen.svg` (у шапці, hero і діалозі),
  EN/UK/RU з вбудованими Noto Sans Regular/Bold (кирилиця), поява вікна,
  анімовані переходи вкладок, hover/press-стани, анімований `AboutDialog`
  (відкриття/закриття, клік поза карткою) і фокус пошуку при старті.
  Перевірено збірку, введення тексту через `wtype`, скриншоти EN/UK/RU,
  вкладки «Налаштування» (RU) та діалогу. `cargo build` у `lumen-app` без
  попереджень; тести `lumen-core` 89 passed (20 ignored), `src-tauri`
  2 passed; попередження `dead_code` прибрано (`cfg(windows, test)` для
  Windows-хелперів).
- **Етап 3 завершено (2026-12-20):** у `crates/lumen-app` підключено пошук
  через `lumen-core` з дебаунсом 350 мс, скасуванням попереднього
  HTTP-запиту (abort + generation guard), індикатором завантаження
  (пульсуючі скелетони), двоколонковими плитками (назва, категорія, рівень
  довіри Official/Verified/Community, рейтинг, кількість джерел, розмір,
  тип групи, попередження «без офіційного джерела»), фільтром категорій
  (All/Apps/Documents/Media/Archives) без повторного запиту, порожнім
  станом і станом помилки. Клік по плитці відкриває анімований діалог
  джерел (рівні довіри, ризик, розмір, сідвери, кнопка Download/Add
  torrent); дія виконує `resolve_download` + `start_download` (або
  `torrent_start` для magnet), для `risk == "danger"` показує діалог
  підтвердження, після успіху закриває діалог і показує toast; мова
  перемикається миттєво (плитки/діалог перебудовуються, мова зберігається
  в SQLite), історія пошуку зберігається. Перевірено: живий пошук «vlc» і
  «7zip» (debounce + Enter), скриншоти EN/UK, діалог джерел, ризик-діалог і
  реальне завантаження `vlc-0.0.4.tgz` (449 358 байт) у тимчасову теку;
  `lumen-app` 5 тестів passed, попереджень немає.
- **Етап 4 завершено (2026-12-21):** у `crates/lumen-app` додано вкладку
  «Завантаження»: картки HTTP-завантажень і торентів, прогрес-бар із
  анімованим відблиском, швидкість, відсоток і ETA (en/uk/ru), пауза,
  продовження, скасування з двокроковим підтвердженням (4 с), видалення
  завершених, «Показати файл» (теку через `xdg-open`), черга з
  `concurrent_downloads`, оновлення з подій `UiEvents` (прогрес, видалення,
  тости). Після перезапуску активні завдання відновлюються
  (`Core::restore`), перерване `.part`-завантаження докачується. Діалог
  деталей торента з вкладками «Файли» (пріоритети 0/1/2/3), «Піри»,
  «Трекери», статус/швидкості/AV, пауза/продовження/видалення; деталі
  опитуються кожні 700 мс, поки діалог відкритий. Виправлено міграцію
  `20261221000001_download_tasks_updated_at.sql` (без `updated_at` записи
  завдань мовчки не зберігалися) і додано `build.rs` у `lumen-core`, щоб
  зміни міграцій перезбирали крейт; тест `torrent_task_persistence_roundtrip`
  перевіряє збереження торентів. Перевірено: реальне завантаження
  7-Zip MSI (2 003 456 байт), скасування/відновлення після перезапуску в
  завершене, картка торента й діалог деталей (скриншоти), `lumen-app`
  6 тестів passed, `lumen-core` 90 passed (20 ignored), `src-tauri`
  2 passed; попереджень немає.
- **Етап 5 завершено (2026-12-21):** у `crates/lumen-app` додано чотири
  системні вкладки. «Драйвери»: вкладки Hardware ID / Unknown / All devices,
  приклади ID за платформою (Linux PCI, Windows), пошук драйверів через
  `lumen_core::search_drivers` із скасуванням за generation-guard, картки
  драйверів (рівень довіри, джерело, ризик, версія/дата/розмір, продукти),
  завантаження в застосунок (ім'я файлу з URL або `{title}.cab` на Windows),
  кнопка «Встановити» на Linux із діалогом `DriverInstallDialog`:
  підготовка (фаза 4, `installer::prepare`), підтвердження з планом і
  командою, виконання (`installer::install`), етапи `resolving`/
  `downloading`/`installing`/`terminal` і лог (до 1000 рядків) із
  `UiEvents::driver_status/driver_log`, результат/помилка, закриття
  заблоковано під час роботи. «Оновлення»: `check_software_updates`,
  картки INSTALLED/AVAILABLE/SOURCES, фільтр, порожній стан, картки
  оновлень із копіюванням команди (wl-copy/xclip/xsel або Windows `clip`).
  «Встановлені»: `get_software_inventory`, картки кількості, пошук, чіпи
  джерел (All/AUR/pacman…), пагінація по 100. «Історія»:
  `get_search_history(100)`, повторний пошук за записом (перехід на
  «Пошук»), очищення з тостом. Ліниве завантаження за `view-changed`,
  перемальовка при зміні мови; додано `Clone` для `SearchHistoryEntry`.
  Тести: `lumen-app` 12 passed, `lumen-core` 91 passed (20 ignored),
  `src-tauri` 2 passed; попереджень немає. Скриншоти вкладок 2–5
  (`/tmp/lumen-stage5-*.png`) на реальних даних машини: 1091 застосунок,
  `AUR · pacman`, 0 оновлень, історія з БД.
- **Етап 6 завершено (2026-12-21):** у `lumen-core` додано `settings.rs`
  (`AppSettings`, нормалізація, читання/запис/скидання в SQLite, тести) і
  `updater.rs`: читання `latest.json`, вибір платформи (`linux-x86_64`,
  `linux-x86_64-appimage` за `APPIMAGE`, `windows-x86_64-nsis`), порівняння
  версій, завантаження з прогресом, перевірка Minisign через
  `minisign-verify` (публічний ключ як у `tauri.conf.json`, перевірка
  `version:` у trusted comment), атомарна заміна виконуваного файлу на
  Linux і запуск NSIS-інсталятора на Windows. `LUMEN_UPDATE_ENDPOINT`
  дозволяє вказати інший endpoint (тести/дзеркало). У `lumen-app`
  переписано «Налаштування»: мова, тека завантажень (редагування + шлях за
  замовчуванням), одночасні завантаження 1–8, авто-відкриття теки після
  завершення (`xdg-open`/`explorer`), «Перевірити оновлення», кнопка
  «Деталі та ліцензії», «Зберегти»/«Скинути». Діалог «Про» розширено
  переліком сторонніх ліцензій. Додано анімований `UpdateDialog` (версія,
  нотатки, прогрес у байтах/відсотках, етапи завантаження/встановлення/
  перезапуску, помилка) і тиху перевірку оновлень під час запуску з
  ручною перевіркою та тостами («оновлено»/«не вдалося перевірити»).
  Налаштування з DB застосовуються під час старту (мова, тека,
  конкурентність, авто-відкриття). Тести: `lumen-core` 98 passed
  (20 ignored), `lumen-app` 14 passed, `src-tauri` 2 passed; попереджень
  немає. Скриншоти: налаштування, «Про» з ліцензіями, діалог оновлення
  (через локальний `latest.json`) — `/tmp/lumen-stage6-*.png`. Примітки:
  (1) тема зберігається в `AppSettings`, але візуально застосунок поки має
  фіксовану пастельно-темну тему; (2) Windows-гілка автооновлення
  (запуск NSIS `/S`) компілюється, але не перевірена на Windows;
  (3) ручна перевірка оновлень на приватному репозиторії очікувано
  показує тост «Не вдалося перевірити оновлення» (HTTP 404).
- **Етап 7 завершено (2026-12-21):** у `crates/lumen-app` додано
  `src/native.rs`: нативний вибір теки через `rfd` (XDG-портал / COM / Cocoa),
  відкриття файлу й теки (`open`), показ файлу в файловому менеджері
  (`explorer /select,` на Windows, `FileManager1.ShowItems` на Linux із
  запасним відкриттям теки, Finder на macOS), сповіщення
  (`notify-rust` на Linux, WinRT toast на Windows; помилки ігноруються, бо
  є внутрішній toast). Іконки згенеровано з `Installers/linux/lumen.svg`:
  `crates/lumen-app/icons/lumen.png` (256), `lumen-tray.png` (64),
  `lumen.ico` (7 розмірів), копія `Installers/windows/lumen.ico`; у Slint
  `Window.icon`, `SystemTrayIcon` (`LumenTray`: Show / Check updates / Quit),
  `slint::set_xdg_app_id("lumen")` до показу вікна, `build.rs` вбудовує
  іконку й метадані Windows через `winresource`. Трей працює, поки
  застосунок запущений; закриття вікна завершує процес (щоб не «застрягти»
  без системного трею на Hyprland). UI: у «Налаштуваннях» кнопки
  «Вибрати теку…» і «Відкрити теку», у «Завантаженнях» — «Відкрити теку» в
  шапці, у завершеній картці — «Відкрити» і «Показати в теці»; завершені
  картки отримали м'яку появу й зелену рамку. Нативні сповіщення
  надсилаються на завершення/помилку завантаження й торента. Клавіатура:
  `Escape` закриває верхній діалог, `Ctrl+1…7` перемикає вкладки,
  `Ctrl+F`/`Ctrl+K` фокусують пошук, `Ctrl+Q` виходить; реалізовано
  `FocusScope` + `KeyBinding`. Доступність: `accessible-role`/`accessible-label`
  для навігації, кнопок, плиток, полів пошуку/фільтрів і перемикача
  авто-відкриття; кнопки отримали фокус і активацію з клавіатури
  (`Enter`/`Space`) з видимою рамкою фокуса. Тести: `lumen-app` 17 passed
  (3 нові для `native`), `lumen-core` 98 passed (20 ignored), `src-tauri`
  2 passed; попереджень немає. Linux QA: скриншоти
  `/tmp/lumen-stage7-search.png`, `/tmp/lumen-stage7-settings.png`,
  `/tmp/lumen-stage7-downloads.png`, `/tmp/lumen-stage7-dialog-before.png`/
  `-after.png`; введення тексту в пошук і закриття діалогу `Escape`
  перевірено. Обмеження: синтетичні комбінації Ctrl+… через
  `hl.dsp.send_key_state` на Hyprland не передають модифікатори в Slint
  (перевірено окремо), тому комбінації вкладок залишається перевірити
  вручну/на реальній клавіатурі; Windows-гілки (`winresource`, WinRT toast,
  `explorer /select,`) не збиралися й не тестувалися на Windows — перенесено
  на Етап 8 (CI/інсталятор). Порівняння Ctrl+Q тощо з реальною клавіатурою —
  ручна перевірка.
- **Етап 8 завершено (2026-12-21):** пакування й перехід на нативний стек.
  Додано `crates/lumen-sign` (Minisign-підпис активів, сумісний із
  `tauri signer sign --app-version`: base64 `.sig` із trusted comment
  `timestamp:…\tfile:…\tversion:…`; приймає `TAURI_SIGNING_PRIVATE_KEY` як
  base64, сирий вміст або шлях, і `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`).
  `scripts/build-linux-release.sh` збирає `Lumen_v0.1.7_linux_x86_64.tar.gz`
  (бінарник + `install.sh`, `uninstall.sh`, `lumen.svg`, `README.txt`),
  AppImage (`appimagetool`, AppDir з `AppRun`/`.desktop`/іконкою) і сирий
  `lumen-linux-x86_64`, підписує їх тим самим ключем. Windows:
  `Installers/windows/lumen.nsi` (NSIS, per-user install у
  `%LOCALAPPDATA%\Programs\Lumen`, ярлики, HKCU Uninstall, silent `/S`
  зупиняє процес, замінює файли й запускає нову версію),
  `build-windows.ps1`/`build-release.ps1` переписані на
  `cargo build --release` + `makensis` + `lumen-sign`. Workflow
  `.github/workflows/build.yml` повністю без Node/Tauri/WebKit: Linux і
  Windows job'и ставлять лише Rust/NSIS/`appimagetool`, ганяють тести
  `lumen-core`/`lumen-app`/`lumen-sign`, збирають і підписують активи;
  release job генерує `latest.json` і публікує реліз із нотатками 0.1.7.
  Версію піднято до `0.1.7` у Cargo.toml, `ui/app.slint`, `install.sh`,
  README/документації. Видалено `src/` (React), `src-tauri/` (Tauri),
  `index.html`, `package*.json`, `tsconfig*.json`, `vite.config.ts`;
  `docs/adr/ADR-001` уже `SUPERSEDED` (уточнено), ADR-015 позначено
  реалізованим у 0.1.7, ADR-012 отримав примітку про нативний updater,
  оновлено `docs/adr/INDEX.md`, `docs/ROADMAP.md`, README, `Installers/**`.
  Локальна перевірка: `lumen-app` 17 passed, `lumen-core` 98 passed
  (20 ignored), `lumen-sign` 2 passed; release-збірка, tar.gz + `install.sh`
  (у тимчасовий HOME) і запуск AppImage перевірено; `ldd` без
  WebKit/GTK/X11/Wayland/xkb. Підпис і генерація `latest.json` перевірені
  на тестовому ключі Tauri (версія 0.1.7 у trusted comment для всіх 4
  платформ). Windows-збірка/NSIS перевіряються CI на `windows-latest`
  (локально немає mingw/Windows); реальне оновлення 0.1.6 → 0.1.7 можливе
  після тегу `v0.1.7` і публічного доступу до релізів.
- Тег `v0.1.6` пересунуто (force) на коміт
  `27d87f595a1e4ab460927c915462cc8f08f63083` — hotfix-коміт
  (`6046b23` фікс `custom-protocol` + `27d87f5` зірка логотипу 28px).
- CI-запуск `50633395798` завершився успішно (Linux, Windows NSIS,
  публікація релізу); артефакти workflow видалено (`0`).
- Перевірено `latest.json` із релізу: версія `0.1.6`, платформи
  `linux-x86_64`, `linux-x86_64-appimage`, `windows-x86_64`,
  `windows-x86_64-nsis`; нові `.sig` підписано CI-ключем і збігаються з
  `pubkey` у `tauri.conf.json`.
- Активи релізу `v0.1.6` (усі оновлені 2026-12-20):
  - `Lumen_0.1.6_x64-setup.exe` + `.sig` (лише NSIS; MSI не збирається);
  - `Lumen_0.1.6_amd64.AppImage` + `.sig`;
  - `Lumen_v0.1.6_linux_x86_64.tar.gz` (8 969 580 байт);
  - `lumen-linux-x86_64` + `.sig` (21 446 696 байт, sha256
    `93e0162211d2dd48ae3381e40672e91d1ecc01fa4e6374363ec0f7194a37a5a5`);
  - `latest.json`, `SHA256SUMS.txt`.
- Перевірено завантажений реліз: `sha256sum -c` для доступних файлів — OK;
  бінарник із `tar.gz` байт-у-байт дорівнює `lumen-linux-x86_64`;
  `install.sh` встановив його в `~/.local/bin/lumen`; застосунок запускається,
  показує повний інтерфейс (не сторінку помилки) і зірку в шапці.
- Actions storage очищено після релізу: artifacts `0`, caches `0`.
- Локальні перевірки перед релізом:
  - `cargo test --lib` — 91 passed, 0 failed, 20 ignored;
  - `npm run build` — успішно;
  - YAML, `tauri.conf.json`, bash-синтаксис і генерація `latest.json` на
    тестових підписах — успішно.

## Що зроблено у 0.1.6

### Hotfix 2026-12-20 (перезапис активів `v0.1.6`)

- Симптом: вікно показувало «Could not connect to localhost: Connection
  refused». Причина: `tauri` `build.rs` вмикає `dev` без фічі
  `custom-protocol`, а автономний бінарник збирали `cargo build --release`
  без неї — він вантажив `http://localhost:1420` замість вбудованого
  `dist/`. AppImage/NSIS з `npm run tauri build` були цілі.
- Виправлення: у `src-tauri/Cargo.toml` додано
  `custom-protocol = ["tauri/custom-protocol"]`; workflow і локальні
  інструкції збирають автономний бінарник із `--features custom-protocol`.
- Логотип у шапці замінено на вбудований SVG тієї самої чотирипроменевої
  зірки, що в `Installers/linux/lumen.svg` (розмір 28 px).
- Тег `v0.1.6` пересунуто на hotfix-коміт і перезібрано CI; ключ Minisign
  CI (`TAURI_SIGNING_PRIVATE_KEY`) підписав нові активи.

- Центр драйверів став платформним (ADR-013):
  - Windows — Microsoft Update Catalog;
  - Linux — пакети дистрибутивів: Arch (`pacman -Sp`), Debian/Ubuntu
    (`apt-get --print-uris`), Fedora/rpmfusion (розбір metadata); NVIDIA за
    PCI vendor id `10DE`, для AMD/Intel — пояснення про драйвер у ядрі.
- Привілейоване встановлення драйвера на Linux (ADR-014):
  `prepare_driver_install` / `install_driver`, підтвердження з показом
  команди, `pkexec` з fallback на термінал із `sudo`, потік статусу/логів,
  заборона паралельних встановлень, без автоперезавантаження.
- SQLite persistence (ADR-009):
  - `driver_hardware_id` у `download_tasks` (міграція
    `20261216000001_driver_hardware_id.sql`);
  - відновлення активних HTTP- і торент-завдань після перезапуску;
  - збереження черги, скасування з підтвердженням, видалення завершених
    записів (`delete_download`, event `download-removed`).
- Вбудований BitTorrent (`librqbit`) зафіксовано в ADR-010 (замінює ADR-006);
  HTTP-рушій отримав `.part`-продовження, per-task керування та захист від
  колізій імен.
- Ліцензія GNU AGPL-3.0-or-later зафіксована в ADR-011 (замінює ADR-007).
- Автооновлення Minisign + `tauri-plugin-updater` зафіксовано в ADR-012.
- ADR-003, ADR-006, ADR-007 позначені `SUPERSEDED` з посиланнями на нові.
  `docs/adr/INDEX.md` оновлено; наступний номер — `ADR-015`.
- Windows MSI (WiX) прибрано зі збірки, workflow, `generate-latest-json.py`,
  `tauri.conf.json`, скриптів `Installers/windows/*.ps1` і документації.
- Оновлено документацію: `README.md`, `docs/ROADMAP.md`,
  `docs/PROJECT_VISION.md`, `Installers/**`, release notes у workflow.

## Зміни після 0.1.8 (не закомічено)

- **UI**: у `SourceRow` прибрано дубльовану risk-мітку, фіксовану висоту
  (тепер рядок росте за вмістом) і альфа-анімації фону/рамки, що давали
  градієнтні артефакти; `SourceDialog` став адаптивним (до 760×620),
  використовує суцільний фон без напівпрозорих градієнтів і має підказку
  прокрутки для довгих списків.
- **Категорія «Ігри»**: спільний модуль `lumen-core/src/search/category.rs`;
  Mindustry та інші ігри (`.minds`, `.nsp`, `.wad`, `.love`, game-хости,
  ключові слова) класифікуються як `game`, а не `app`; додано фільтр-пігулку
  «Ігри» та локалізовані підписи.
- **`yt-dlp`**: модуль `lumen-core/src/ytdlp.rs` — пошук бінарника
  (`LUMEN_YTDLP`, sidecar, `PATH`), підтримка медіа-хостів у веб-пошуку,
  fallback у завантажувачі, розбір прогресу, пауза/скасування. Опційно:
  без `yt-dlp` поведінка не змінюється.
- **Екстрактор файлів зі сторінок**: `lumen-core/src/page.rs` — нативний Rust
  (без нових залежностей): `<a>/<area>/<source>/<video>/<audio>/<embed>/
  <object>`, `og:video`/`og:audio`, голі URL у видимому тексті,
  same-host `<include-fragment>`, розв’язання відносних URL, фільтрація
  CSS/JS/шрифтів, обмежена перевірка посилань без розширення (HEAD/GET
  `Range`, `Content-Disposition`), групування/дедуплікація. Інтегровано у
  `search/web.rs` (до 3 сторінок і 6 файлів з кожної під час веб-пошуку) та в
  `resolver.rs` (`resolve_generic`: вибір основного файлу зі сторінки).
- **`gallery-dl` (опційно)**: `lumen-core/src/gallerydl.rs` — пошук бінарника
  (`LUMEN_GALLERY_DL`, sidecar, `PATH`), підтримка відомих галерей, отримання
  прямих URL через `--get-urls --range 1-N`; далі звичайний HTTP-двигун.
- **Декларативні рецепти й підписаний каталог**: `lumen-core/src/recipes.rs`,
  `search/recipes.rs`, `recipes_default.json` (GNU FTP, Apache). Каталог
  `recipes.json` + `.minisig` перевіряється Minisign-ключем `UPDATE_PUBKEY`,
  кешується в `<data_dir>/recipes.json`; фонове оновлення на старті
  (`refresh_default_background`, endpoint можна змінити через
  `LUMEN_RECIPES_ENDPOINT`, файл — `LUMEN_RECIPES_FILE`).
- **Нові провайдери**: GitLab, Codeberg (Forgejo API; резолвер бере release
  asset або архів гілки), AUR (снапшот `.tar.gz`), Homebrew Cask (кеш
  `cask.json` 6 год), AppImageHub (кеш `apps.json`), плюс резолвери
  `resolve_gitlab`/`resolve_codeberg`. Веб-пошук отримав fallback
  DuckDuckGo → SearXNG (`LUMEN_SEARXNG_URL`/Налаштування) → Bing RSS.
- **RSS/Atom**: `page::extract_feed_links` розпізнає RSS/Atom-фіди й витягує
  посилання так само, як зі HTML-сторінки.
- **UI**: кнопка швидкого завантаження `↓` на плитці (`on_quick_download`,
  обирає перше не-`danger` джерело, небезпечні — через `RiskDialog`); бейджі
  платформ у `TileData.platforms_label` (Windows/Linux/macOS/Android/iOS/JAR).
  «Оновити все» й показ команди в рядку оновлення вже були наявні — перевірено.
- **Налаштування інструментів**: поля `ytdlp_path`, `gallerydl_path`,
  `searxng_url`; статус `yt-dlp`/`gallery-dl`; кнопка «Встановити yt-dlp»
  (завантаження з GitHub Releases + перевірка SHA-256 у
  `<data_dir>/tools`); плейлисти/канали `yt-dlp` розгортаються через
  `--flat-playlist --playlist-end 8`.
- **Багатопотоковість**: `download_file_segmented` у `downloader.rs`
  (4–8 `Range`-з'єднань для файлів ≥4 МБ, `Accept-Ranges: bytes`), прогрес
  через mpsc-монітор; при помилці/паузі seg0 зберігається як `.part` для
  resume, при відмові сервера — автоматичний fallback на один потік.
- **ADR-017 (Windows драйвери)**: створено
  `docs/adr/ADR-017-windows-driver-installation.md` і чисті команди
  `windows_package_kind`/`windows_extract_cab_spec`/`windows_install_spec`/
  `windows_elevated_spec` (expand/pnputil/msiexec + PowerShell RunAs) з
  тестами. Повний Windows-runtime ще не підключено (потрібен Windows CI/VM).
- **Перевірка Windows (статична)**: `lumen.nsi` містить `MUI_PAGE_LICENSE`
  з `LICENSE`, усі файли (`LICENSE`, `NOTICE`, `TRADEMARK.md`,
  `THIRD_PARTY_NOTICES.md`, `licenses/*.txt`, `licenses/README.md`, іконка)
  існують; `makensis`/Windows VM у цьому середовищі відсутні, тому живий
  smoke test (вікно ліцензії, `%LOCALAPPDATA%\Programs\Lumen`, ярлики)
  залишається ручним кроком на Windows.

## Що НЕ зроблено / відомі обмеження

1. **Автооновлення не працює, поки репозиторій приватний.**
   Endpoint `https://github.com/codevizard-droid/lumen/releases/latest/download/latest.json`
   віддає 404 без авторизації; токен у застосунок не вбудовано.
   Перевірка під час запуску тихо ігнорує помилку (`crates/lumen-app`), ручна перевірка
   в Налаштуваннях показує `update.check_failed`. Після відкриття репозиторію
   (або зміни endpoint на публічне дзеркало новим релізом) код працює без змін.
   Репозиторій **не відкривати** без окремого рішення власника.
2. **Встановлення драйверів на Windows не реалізовано** (UAC, `expand`,
   `pnputil /add-driver /install`). Потрібен окремий ADR (наступний вільний
   номер — `ADR-017`) і реалізація.
3. **Автоочищення артефактів у workflow не спрацювало в релізному запуску.**
   Крок `Delete workflow artifacts` завершився без помилок, але 3 артефакти
   залишилися; їх видалено вручну через GitHub API. Потрібно перевірити крок
   (можливо, `gh api --paginate` / права токена / момент виконання) і
   переконатися, що наступний тег не лишає артефактів. Кешів немає.
4. **Windows Authenticode не налаштовано** (немає сертифіката); Minisign
   підписи оновлень працюють, але SmartScreen може попереджати.
5. Старі релізи `v0.1.0`–`v0.1.5` не чіпалися (у `v0.1.5` ще є MSI-актив —
   якщо потрібно прибрати, робити окремо й обережно).
6. У `docs/adr/INDEX.md` ADR-001, ADR-004, ADR-005 досі `PROPOSED` — це
   очікувані записи, які ще не отримали явного схвалення власника.

## Наступні кроки

1. **Реліз 0.1.8 опубліковано (2026-12-22, CI `51105568834`)** з
   UX-редизайном, оновленнями програм у застосунку (ADR-016) і ліцензійним
   аудитом. Версію `0.1.7` і тег `v0.1.7` не рухати. Після релізу — ручний
   Windows smoke test (зокрема сторінка ліцензії NSIS і файли в `$INSTDIR`) та
   живий тест оновлення 0.1.7 → 0.1.8, коли репозиторій стане публічним або
   з'явиться дзеркало.
2. **Нативний GUI-перепис завершено (етапи 0–8, 0.1.7).** Уся подальша
   розробка знову відкрита. Реліз `v0.1.7` уже опубліковано
   (`50884381003`).
3. Виправити автоочищення артефактів у `.github/workflows/build.yml` (у
   запуску 50633395798 крок відпрацював і артефактів `0`, але варто
   перевіряти на кожному релізі).
4. Вирішити з власником, коли відкривати репозиторій або чи потрібне публічне
   дзеркало релізів для автооновлення; після цього перевірити реальний цикл
   оновлення.
5. Далі за планом: Windows-встановлення драйверів (ADR-017, UAC +
   `pnputil`/`expand`), політика верифікації (M4: хеші, підписи, репутація),
   якість тестів і релізний процес.

## Корисні команди та факти

- Запуск CI: push тегу `v*` (workflow `Build installers`) або
  `workflow_dispatch`; звичайний push у `main` CI не запускає.
- Пересування тегу для перезбірки тієї самої версії:
  ```bash
  git tag -f -a v0.1.6 -m "Lumen 0.1.6" <commit>
  git push --force origin v0.1.6
  ```
  Не робити цього без потреби й не рухати тег на документаційний коміт без
  перезбірки.
- Ключі підпису оновлень: GitHub Secrets `TAURI_SIGNING_PRIVATE_KEY`,
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; локально
  `~/.config/lumen/updater/lumen.key` (поза git, не комітити).
- Швидка перевірка релізу:
  ```bash
  gh release view v0.1.6 --json assets --jq '.assets[].name'
  gh release download v0.1.6 -p latest.json -D /tmp/lumen-release
  ```
  Звичайний `curl` на `releases/download/...` для приватного репо дає 404 —
  це очікувано.
- Локальні тести (нативний стек, без Node/Tauri):
  ```bash
  cargo test --lib --manifest-path crates/lumen-core/Cargo.toml
  cargo test --manifest-path crates/lumen-app/Cargo.toml
  cargo test --manifest-path crates/lumen-sign/Cargo.toml
  cargo build --release --manifest-path crates/lumen-app/Cargo.toml
  scripts/build-linux-release.sh --no-sign   # + APPIMAGETOOL=... для AppImage
  python3 scripts/generate-latest-json.py   # лише з VERSION/RELEASE_TAG/REPOSITORY/ARTIFACTS_DIR
  ```
- `crates/lumen-core/src/search/driver.rs`: Windows-модуль `catalog` має бути
  `pub(super)`, інакше Windows-тест не компілюється.
