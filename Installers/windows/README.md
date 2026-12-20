# Lumen — релізні інсталятори

Tauri створює платформні інсталятори. Сторінка релізу публікує їх без зміни
версії застосунку:

| Платформа | Файли | Примітки |
| --- | --- | --- |
| Windows | `Lumen_<версія>_x64-setup.exe` | NSIS. Меню «Пуск» + необов'язковий ярлик на робочому столі, встановлення для користувача. Єдиний Windows-формат; MSI більше не збирається. |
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
підпису оновлень:

- `TAURI_SIGNING_PRIVATE_KEY` — вміст приватного ключа Minisign (файл
  `lumen.key`; можна також передати шлях до нього на runner).
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — пароль цього ключа.

Публічний ключ уже прописаний у `src-tauri/tauri.conf.json`
(`plugins.updater.pubkey`). Приватний ключ ніколи не комітиться: `.gitignore`
виключає `*.key`, `*.key.pub` і `*.sec`.

Надішліть тег, і CI збере обидві платформи, підпише активи й опублікує
`latest.json`:

```bash
git tag -a v0.1.6 -m "Lumen 0.1.6"
git push origin v0.1.6
```

Робочий процес `.github/workflows/build.yml`:

- збирає Linux standalone бінарник, `tar.gz`, AppImage та Windows NSIS `.exe`
  (`--bundles nsis`; MSI не збирається);
- підписує активи Minisign і завантажує `.sig` поруч із файлами;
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
> для плагіна оновлень (перевірка під час запуску це тихо ігнорує, ручна
> перевірка показує помилку). Для автооновлення зробіть репозиторій публічним
> або опублікуйте `latest.json` та активи в публічному дзеркалі й змініть
> endpoint у `tauri.conf.json` новим релізом. Детальніше —
> [`docs/adr/ADR-012-minisign-auto-update.md`](../../docs/adr/ADR-012-minisign-auto-update.md).

Також можна запустити вручну: **Actions → Build installers → Run workflow**.

Щоб перезібрати ту саму версію на місці, пересуньте наявний тег на новий
коміт і надішліть його примусово; CI замінить активи релізу з тими самими
назвами:

```bash
git tag -f -a v0.1.6 -m "Lumen 0.1.6"
git push --force origin v0.1.6
```

## Варіант B — локальна збірка

Передумови:

1. **Rust** — https://rustup.rs (`stable-x86_64-pc-windows-msvc`)
2. **Node.js 20+** — https://nodejs.org
3. **Microsoft C++ Build Tools** — компонент «Desktop development with C++»
4. **WebView2** — є у Windows 10/11; інсталятор доставить його за потреби
5. **Ключ підпису оновлень** — для повної збірки з `.sig` задайте
   `TAURI_SIGNING_PRIVATE_KEY` (вміст `lumen.key` або шлях до файлу) та
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Без ключа можна зробити локальну
   непідписану збірку з `--no-sign` (файли `.sig` не створюються).

### Windows

З кореня репозиторію:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "C:\path\to\lumen.key" -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "пароль ключа"
Set-ExecutionPolicy -Scope Process Bypass
.\Installers\windows\build-release.ps1
```

Скрипт запускає `npm ci`, тести Rust, збирає NSIS-пакет разом із підписом
`.sig`, копіює поточну версію до `Installers\windows\` (видаляючи файли
старіших версій) і записує `SHA256SUMS.txt`. `build-windows.ps1` збирає той
самий пакет; якщо ключ не задано, він автоматично додає `--no-sign` і
попереджає про відсутність `.sig`.

Результат (у `src-tauri\target\release\bundle\nsis\` і скопійовано в
`Installers\windows\`):

```
Lumen_<версія>_x64-setup.exe
Lumen_<версія>_x64-setup.exe.sig
SHA256SUMS.txt
```

Для локальної непідписаної збірки без ключа:

```powershell
.\Installers\windows\build-windows.ps1
# або напряму:
npm run tauri build -- --bundles nsis --no-sign
```

### Linux

Linux-збірки потрібно робити на Linux (або через GitHub Actions). З checkout
Linux:

```bash
npm ci
(cd src-tauri && cargo test --lib) && (cd crates/lumen-core && cargo test --lib)
export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.config/lumen/updater/lumen.key)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.config/lumen/updater/lumen.key.password)"

# 1. Автономний бінарник збирається ДО AppImage: tauri build патчить
#    target/release/lumen маркером AppImage, а tar.gz має містити сирий бінарник.
npm run build
cargo build --release --features custom-protocol --manifest-path src-tauri/Cargo.toml
rm -rf release appimage-out updater-out
mkdir -p release appimage-out updater-out
cp src-tauri/target/release/lumen updater-out/lumen-linux-x86_64
version="$(node -p "require('./package.json').version")"
./node_modules/.bin/tauri signer sign --app-version "$version" updater-out/lumen-linux-x86_64

# 2. AppImage збирається окремо; Tauri сам створює .AppImage.sig.
npm run tauri build -- --bundles appimage
cp src-tauri/target/release/bundle/appimage/*.AppImage appimage-out/
cp src-tauri/target/release/bundle/appimage/*.AppImage.sig appimage-out/

# 3. tar.gz містить автономний бінарник (не AppImage) і скрипти.
cp Installers/linux/README.txt Installers/linux/install.sh Installers/linux/uninstall.sh Installers/linux/lumen.svg release/
cp updater-out/lumen-linux-x86_64 release/lumen
chmod 755 release/lumen release/install.sh release/uninstall.sh
tar -czf Lumen_v${version}_linux_x86_64.tar.gz -C release .
```

Результат: `Lumen_v<версія>_linux_x86_64.tar.gz` з автономним бінарним файлом
`lumen`, `install.sh`, `uninstall.sh`, іконкою та `README.txt`; AppImage і
`lumen-linux-x86_64` з `.sig` публікуються окремими активами. CI виконує саме
ці кроки й додає `latest.json`. Формати `.deb` і `.rpm` не плануються.

## Автооновлення та підписи Minisign

`src-tauri/tauri.conf.json` має `bundle.createUpdaterArtifacts: true` і
`plugins.updater.requireSignedVersion: true`. Tauri CLI під час збірки підписує
кожен інсталятор/AppImage ключем із `TAURI_SIGNING_PRIVATE_KEY` і створює
`<файл>.sig`; у trusted comment підпису записується `version:<версія>`, яку
плагін звіряє з версією в `latest.json`. Автономний `lumen-linux-x86_64`
підписується окремо командою `tauri signer sign --app-version <версія>`.

CI формує `latest.json` із реальних `.sig` і публікує його разом з активами.
Застосунок перевіряє оновлення під час запуску та в Налаштуваннях, показує
прогрес, перевіряє підпис і перезапускається (на Windows запускається
NSIS-інсталятор).

## Заміна наявного релізу

1. Нічого не підвищуйте: залиште версію в `package.json`,
   `src-tauri/tauri.conf.json` і `src-tauri/Cargo.toml` як є.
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
