# Lumen — передача справ наступному агенту

Дата: 2026-12-16
Репозиторій: `codevizard-droid/lumen` (наразі **приватний**)

## Поточний стан

- Версія `0.1.6` випущена: GitHub Release `v0.1.6` опубліковано 2026-12-16.
- Гілка `main` запушена в `origin`.
- Тег `v0.1.6` вказує на коміт `3c6230be3cf9f441a9c9028c093b55781db1f626`
  (останній коміт релізу; після нього в `main` може бути лише цей документ).
- Стара гілка `origin/feat/linux-drivers-download-queue` видалена після того,
  як усі цінні зміни перенесено в `main`.
- CI-запуск `49844104416` завершився успішно: Linux, Windows (NSIS) і
  публікація релізу.
- Перевірено `latest.json` із релізу: версія `0.1.6`, платформи
  `linux-x86_64`, `linux-x86_64-appimage`, `windows-x86_64`,
  `windows-x86_64-nsis`; платформи MSI немає.
- Активи релізу `v0.1.6`:
  - `Lumen_0.1.6_x64-setup.exe` + `.sig` (лише NSIS; MSI не збирається);
  - `Lumen_0.1.6_amd64.AppImage` + `.sig`;
  - `Lumen_v0.1.6_linux_x86_64.tar.gz`;
  - `lumen-linux-x86_64` + `.sig`;
  - `latest.json`, `SHA256SUMS.txt`.
- Actions storage очищено вручну після релізу: artifacts `0`, caches `0`.
- Локальні перевірки перед релізом:
  - `cargo test --lib` — 91 passed, 0 failed, 20 ignored;
  - `npm run build` — успішно;
  - YAML, `tauri.conf.json`, bash-синтаксис і генерація `latest.json` на
    тестових підписах — успішно.

## Що зроблено у 0.1.6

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
   номер — `ADR-015`) і реалізація.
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

1. Виправити автоочищення артефактів у `.github/workflows/build.yml` і
   перевірити на наступному релізі/`workflow_dispatch` (без створення зайвих
   артефактів і без кешів).
2. Вирішити з власником, коли відкривати репозиторій або чи потрібне публічне
   дзеркало релізів для автооновлення; після цього перевірити реальний цикл
   оновлення.
3. Спроєктувати Windows-встановлення драйверів (новий ADR-015, UAC +
   `pnputil`/`expand`), потім реалізувати.
4. Далі за дорожньою картою: політика верифікації (M4: хеші, підписи,
   репутація), якість тестів і релізний процес.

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
  (cd src-tauri && cargo test --lib)
  npm run build
  python3 scripts/generate-latest-json.py   # лише з VERSION/RELEASE_TAG/REPOSITORY/ARTIFACTS_DIR
  ```
- `src-tauri/src/search/driver.rs`: Windows-модуль `catalog` має бути
  `pub(super)`, інакше Windows-тест не компілюється.
