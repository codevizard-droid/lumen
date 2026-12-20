# Lumen — передача справ наступному агенту

Дата: 2026-12-20
Репозиторій: `codevizard-droid/lumen` (наразі **приватний**)

## Поточний стан

- Версія `0.1.6` випущена: GitHub Release `v0.1.6` опубліковано 2026-12-16;
  2026-12-20 активи **перезаписано виправленою збіркою** (hotfix, див. нижче).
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

## Що НЕ зроблено / відомі обмеження

1. **Автооновлення не працює, поки репозиторій приватний.**
   Endpoint `https://github.com/codevizard-droid/lumen/releases/latest/download/latest.json`
   віддає 404 без авторизації; токен у застосунок не вбудовано.
   Перевірка під час запуску тихо ігнорує помилку (`App.tsx`), ручна перевірка
   в Налаштуваннях показує `update.check_failed`. Після відкриття репозиторію
   (або зміни endpoint на публічне дзеркало новим релізом) код працює без змін.
   Репозиторій **не відкривати** без окремого рішення власника.
2. **Встановлення драйверів на Windows не реалізовано** (UAC, `expand`,
   `pnputil /add-driver /install`). Потрібен окремий ADR (наступний вільний
   номер — `ADR-016`) і реалізація.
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

1. **Нативний GUI-перепис — наступний і єдиний активний напрям.** ADR-015
   (Slint, GPLv3/AGPL-сумісність) затверджено власником 2026-12-20, ADR-001
   позначено `SUPERSEDED`. Етапи 0–8 — у `docs/ROADMAP.md` (розділ «Нативний
   GUI-перепис»), інша розробка на паузі. Етап 0: Linux/Wayland spike уже
   працює (`spike/slint-ui/`, див. його README) — лишилося перевірити X11,
   Windows та IME. Етап 1 завершено (`crates/lumen-core`, тонкий
   `src-tauri`-адаптер), Етап 2 — каркас `crates/lumen-app` (навігація,
   тема, зірка, i18n, рух, діалог «Про»), Етап 3 — пошук і результати
   (дебаунс/скасування, плитки, рівні довіри, діалог джерел, Download/Add
   torrent, ризик-діалог, toast) через `lumen-core`. Наступний — Етап 4:
   завантаження й торенти (черга, прогрес/швидкість/ETA, пауза/продовження,
   скасування з підтвердженням, видалення, відновлення, деталі торента).
2. Виправити автоочищення артефактів у `.github/workflows/build.yml` (у
   запуску 50633395798 крок відпрацював і артефактів `0`, але варто
   перевіряти на кожному релізі).
3. Вирішити з власником, коли відкривати репозиторій або чи потрібне публічне
   дзеркало релізів для автооновлення; після цього перевірити реальний цикл
   оновлення.
4. Після перепису: Windows-встановлення драйверів (новий ADR, UAC +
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
- Локальні тести:
  ```bash
  (cd crates/lumen-core && cargo test --lib)
  (cd src-tauri && cargo test --lib)
  npm run build
  # автономний бінарник ОБОВ'ЯЗКОВО з фічею custom-protocol, інакше вантажить
  # dev-сервер localhost:1420:
  cargo build --release --features custom-protocol --manifest-path src-tauri/Cargo.toml
  python3 scripts/generate-latest-json.py   # лише з VERSION/RELEASE_TAG/REPOSITORY/ARTIFACTS_DIR
  ```
- `crates/lumen-core/src/search/driver.rs`: Windows-модуль `catalog` має бути
  `pub(super)`, інакше Windows-тест не компілюється.
