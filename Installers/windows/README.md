# Lumen — релізні інсталятори

Lumen 0.1.8 збирається як нативний Rust/Slint-застосунок. Node, Tauri,
WebView2 і WebKitGTK не потрібні. Сторінка релізу публікує інсталятори без
зміни версії застосунку:

| Платформа | Файли | Примітки |
| --- | --- | --- |
| Windows | `Lumen_<версія>_x64-setup.exe` | NSIS. Меню «Пуск» + необов'язковий ярлик на робочому столі, встановлення для користувача, сторінка ліцензії AGPL та файли `LICENSE`, `NOTICE`, `TRADEMARK.md`, `THIRD_PARTY_NOTICES.md`, `licenses/` у теці встановлення. Єдиний Windows-формат; MSI більше не збирається. |
| Windows | `Lumen_<версія>_x64-setup.exe.sig` | Підпис Minisign для автооновлення. |
| Linux | `Lumen_v<версія>_linux_x86_64.tar.gz` | Архів з автономним бінарним файлом `lumen`, `install.sh`, `uninstall.sh`, іконкою та `README.txt`. |
| Linux | `Lumen_<версія>_amd64.AppImage` + `.sig` | Портативний AppImage (окремий файл) і його підпис Minisign. |
| Linux | `lumen-linux-x86_64` + `.sig` | Сирий автономний бінарник для оновлення встановленого `tar.gz`-варіанта. |
| Усі | `latest.json` | Маніфест автооновлення Lumen, який генерується з реальних `.sig` для `linux-x86_64`, `linux-x86_64-appimage`, `windows-x86_64`, `windows-x86_64-nsis`. |
| Усі | `SHA256SUMS.txt` | Контрольні суми файлів релізу. |

Windows-інсталятор не збирається кросплатформено з Linux, тому збирайте його на
Windows або дозвольте це зробити GitHub Actions.

## Варіант A — GitHub Actions (рекомендовано)

Додайте в **Settings → Secrets and variables → Actions** два секрети для
підпису оновлень (ті самі, що використовувалися у 0.1.6):

- `TAURI_SIGNING_PRIVATE_KEY` — вміст приватного ключа Minisign (файл
  `lumen.key` у base64 або сирий вміст; можна також передати шлях до нього).
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — пароль цього ключа.

Публічний ключ уже прописаний у `crates/lumen-core/src/updater.rs`
(`UPDATE_PUBKEY`). Приватний ключ ніколи не комітиться: `.gitignore` виключає
`*.key`, `*.key.pub` і `*.sec`.

Надішліть тег, і CI збере обидві платформи, підпише активи й опублікує
`latest.json`:

```bash
git tag -a v0.1.8 -m "Lumen 0.1.8"
git push origin v0.1.8
```

Робочий процес `.github/workflows/build.yml`:

- запускає тести `lumen-core`, `lumen-app` і `lumen-sign` на Linux та Windows;
- збирає Linux `tar.gz`, AppImage (`appimagetool`) і Windows NSIS `.exe`
  (`makensis`);
- підписує активи Minisign через `crates/lumen-sign` і завантажує `.sig`
  поруч із файлами;
- на тегах `v*` додає активи до GitHub Release;
- генерує `latest.json` скриптом `scripts/generate-latest-json.py`,
  перевіряючи формат `.sig` і збіг версії в підписаному trusted comment;
- після успішного релізу видаляє проміжні artifacts свого run (економія
  Actions storage на Free-плані).

Тег несе версію, а назви файлів залишаються такими самими: щоб перепублікувати
збірку без підвищення версії, видаліть наявні активи релізу й перезапустіть
робочий процес.

> Endpoint автооновлення
> `https://github.com/codevizard-droid/lumen/releases/latest/download/latest.json`
> не використовує авторизацію. Якщо репозиторій приватний, GitHub повертає 404
> (перевірка під час запуску це тихо ігнорує, ручна перевірка показує помилку).
> Для автооновлення зробіть репозиторій публічним або опублікуйте `latest.json`
> та активи в публічному дзеркалі й змініть endpoint новим релізом. Детальніше —
> [`docs/adr/ADR-012-minisign-auto-update.md`](../../docs/adr/ADR-012-minisign-auto-update.md).

Також можна запустити вручну: **Actions → Build installers → Run workflow**.

Щоб перезібрати ту саму версію на місці, пересуньте наявний тег на новий
коміт і надішліть його примусово; CI замінить активи релізу з тими самими
назвами:

```bash
git tag -f -a v0.1.8 -m "Lumen 0.1.8"
git push --force origin v0.1.8
```

## Варіант B — локальна збірка

Передумови для Windows:

1. **Rust** — https://rustup.rs (`stable-x86_64-pc-windows-msvc`)
2. **NSIS** — https://nsis.sourceforge.io (потрібен `makensis` у `PATH`,
   наприклад `choco install nsis -y`)
3. **Ключ підпису оновлень** — для повної збірки з `.sig` задайте
   `TAURI_SIGNING_PRIVATE_KEY` (вміст `lumen.key` або шлях до файлу) та
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Без ключа скрипт збере непідписану
   збірку й попередить про відсутність `.sig`.

### Windows

З кореня репозиторію:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "C:\path\to\lumen.key" -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "пароль ключа"
Set-ExecutionPolicy -Scope Process Bypass
.\Installers\windows\build-release.ps1
```

Скрипт запускає тести Rust (`lumen-core`, `lumen-app`, `lumen-sign`), збирає
`lumen.exe` (`cargo build --release --manifest-path crates/lumen-app/Cargo.toml`),
пакує NSIS-інсталятор, підписує його Minisign і копіює поточну версію до
`Installers\windows\` (видаляючи файли старіших версій) та записує
`SHA256SUMS.txt`. `build-windows.ps1` збирає той самий пакет і друкує шляхи
артефактів; `-SkipTests` пропускає тести.

Результат (у `crates\lumen-app\target\release\nsis\` і скопійовано в
`Installers\windows\`):

```
Lumen_<версія>_x64-setup.exe
Lumen_<версія>_x64-setup.exe.sig
SHA256SUMS.txt
```

Для локальної непідписаної збірки без ключа:

```powershell
.\Installers\windows\build-windows.ps1
```

### Linux

Linux-збірки потрібно робити на Linux (або через GitHub Actions). З checkout
Linux:

```bash
export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.config/lumen/updater/lumen.key)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.config/lumen/updater/lumen.key.password)"

# Потрібен appimagetool (завантажується з AppImage/appimagetool releases):
APPIMAGETOOL=/path/to/appimagetool scripts/build-linux-release.sh
```

Скрипт збирає `Lumen_v<версія>_linux_x86_64.tar.gz` з автономним бінарним
файлом `lumen`, `install.sh`, `uninstall.sh`, іконкою та `README.txt`, а також
AppImage і сирий `lumen-linux-x86_64` з `.sig`-підписами. Результат — у
`dist-release/linux/`. CI виконує саме цей скрипт і додає `latest.json`. Формати
`.deb` і `.rpm` не плануються.

## Автооновлення та підписи Minisign

Підписи створює `crates/lumen-sign`:

```bash
cargo run --manifest-path crates/lumen-sign/Cargo.toml -- <версія> <файл>...
```

Інструмент приймає ключ із `TAURI_SIGNING_PRIVATE_KEY` (base64, сирий вміст
або шлях) і пароль із `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, пише
`<файл>.sig` як base64-кодований Minisign signature box із trusted comment
`timestamp:…\tfile:…\tversion:<версія>`. Це сумісно з `.sig`-файлами 0.1.x і
`latest.json`: застосунок перевіряє підпис, версію в trusted comment і
перезапускається (на Linux замінює бінарник/AppImage, на Windows запускає
NSIS `/S`, який замінює файли й сам запускає нову версію).

CI формує `latest.json` із реальних `.sig` і публікує його разом з активами.

## Заміна наявного релізу

1. Нічого не підвищуйте: залиште версію в `crates/lumen-app/Cargo.toml`,
   `crates/lumen-core/Cargo.toml` і `crates/lumen-sign/Cargo.toml` як є.
2. Зберіть скриптами вище або перезапустіть CI з тим самим тегом.
3. Встановіть свіжий `.exe` (або перетворіть нову збірку на реліз) і
   перевірте зміни в застосунку.
4. Лише після цього видаліть старі активи з GitHub Release і завантажте нові
   `.exe`, `*.sig`, `*.tar.gz`, `*.AppImage`, `lumen-linux-x86_64`,
   `latest.json` та `SHA256SUMS.txt`. Якщо оновлюєте активи вручну,
   перегенеруйте `latest.json` скриптом `scripts/generate-latest-json.py`.

## Підпис коду — що це і навіщо

Підпис Authenticode засвідчує, що інсталятор створено саме вами й не був
змінений після збірки. Скрипт `sign-windows.ps1` приймає шлях до `.pfx` і
пароль (або змінні `LUMEN_CERT_PATH` / `LUMEN_CERT_PASSWORD`) і підписує
вказаний `.exe`. У CI крок підписування Authenticode ввімкнений лише за
наявності секретів `WINDOWS_CERTIFICATE` і `WINDOWS_CERTIFICATE_PASSWORD`.
Це окремо від підписів оновлень Minisign: навіть без Authenticode-сертифіката
автооновлення Lumen перевіряє справжність завантажених файлів і версію.
У `.github/workflows/build.yml` кроки Authenticode-підписування підготовлені,
але закоментовані: щоб увімкнути їх, додайте secrets `WINDOWS_CERTIFICATE` і
`WINDOWS_CERTIFICATE_PASSWORD` та розкоментуйте відповідні кроки. Наразі CI
публікує Windows-інсталятор без Authenticode-підпису.
