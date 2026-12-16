# Lumen — релізні інсталятори

Tauri створює платформні інсталятори. Сторінка релізу публікує їх без зміни
версії застосунку:

| Платформа | Файли | Примітки |
| --- | --- | --- |
| Windows | `Lumen_<версія>_x64-setup.exe` | NSIS. Меню «Пуск» + необов'язковий ярлик на робочому столі, встановлення для користувача. |
| Windows | `Lumen_<версія>_x64_en-US.msi` | WiX. Для керованого / корпоративного розгортання. |
| Linux | `Lumen_<версія>_linux_x86_64.tar.gz` | Архів з автономним бінарним файлом `lumen`, `install.sh`, `uninstall.sh`, іконкою та `README.txt`. |
| Linux | `Lumen_<версія>_amd64.AppImage` | Портативний AppImage (окремий файл). |

Windows-інсталятори не збираються кросплатформено з Linux, тому збирайте їх на
Windows або дозвольте це зробити GitHub Actions.

## Варіант A — GitHub Actions (рекомендовано)

Надішліть тег, і CI збере обидві платформи:

```bash
git tag v0.1.5
git push origin v0.1.5
```

Робочий процес `.github/workflows/build.yml` завантажує артефакти, а на тегах
`v*` додає інсталятори до GitHub Release, звідки їх може завантажити будь-хто
без облікового запису. Тег несе версію, а назви файлів залишаються такими
самими: щоб перепублікувати збірку без підвищення версії, видаліть наявні
активи релізу й перезапустіть робочий процес.

Також можна запустити вручну: **Actions → Build installers → Run workflow**.

Щоб перезібрати ту саму версію на місці, пересуньте наявний тег на новий
коміт і надішліть його примусово; CI замінить активи релізу з тими самими
назвами:

```bash
git tag -f -a v0.1.5 -m "Lumen 0.1.5"
git push --force origin v0.1.5
```

## Варіант B — локальна збірка

Передумови:

1. **Rust** — https://rustup.rs (`stable-x86_64-pc-windows-msvc`)
2. **Node.js 20+** — https://nodejs.org
3. **Microsoft C++ Build Tools** — компонент «Desktop development with C++»
4. **WebView2** — є у Windows 10/11; інсталятор доставить його за потреби

### Windows

З кореня репозиторію:

```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\Installers\windows\build-release.ps1
```

Скрипт запускає `npm ci`, тести Rust, збирає пакети NSIS і MSI, копіює
поточну версію до `Installers\windows\` (видаляючи файли старіших версій) і
записує `SHA256SUMS.txt`. `build-windows.ps1` збирає ті самі пакети, але лише
виводить їхні контрольні суми.

Результат:

```
Installers\windows\Lumen_<версія>_x64-setup.exe
Installers\windows\Lumen_<версія>_x64_en-US.msi
Installers\windows\SHA256SUMS.txt
```

### Linux

Linux-збірки потрібно робити на Linux (або через GitHub Actions). З checkout
Linux:

```bash
npm ci
(cd src-tauri && cargo test --lib)
npm run tauri build -- --bundles appimage

mkdir -p release appimage-out
cp Installers/linux/README.txt Installers/linux/install.sh Installers/linux/uninstall.sh Installers/linux/lumen.svg release/
cp src-tauri/target/release/lumen release/lumen
chmod 755 release/lumen release/install.sh release/uninstall.sh
tar -czf Lumen_<версія>_linux_x86_64.tar.gz -C release .
cp src-tauri/target/release/bundle/appimage/*.AppImage appimage-out/
```

Результат: `Lumen_<версія>_linux_x86_64.tar.gz` з автономним бінарним файлом
`lumen`, `install.sh`, `uninstall.sh`, іконкою та `README.txt`; AppImage
публікується окремим активом. CI виконує саме ці кроки. Формати `.deb` і
`.rpm` не плануються.

## Заміна наявного релізу

1. Нічого не підвищуйте: залиште версію в `package.json`,
   `src-tauri/tauri.conf.json` і `src-tauri/Cargo.toml` як є.
2. Зберіть скриптами вище.
3. Встановіть свіжий `.exe` (або перетворіть нову збірку на реліз) і
   перевірте зміни в застосунку.
4. Лише після цього видаліть старі активи з GitHub Release і завантажте нові
   `.exe`, `.msi`, `*.tar.gz`, `*.AppImage` та `SHA256SUMS.txt`.

## Підпис коду — що це і навіщо

Підпис Authenticode засвідчує, що інсталятор створено саме вами й не був
змінений після збірки. Скрипт `sign-windows.ps1` приймає шлях до `.pfx` і
пароль (або змінні `LUMEN_CERT_PATH` / `LUMEN_CERT_PASSWORD`) і підписує
вказаний `.exe` чи `.msi`. У CI крок підписування ввімкнений лише за наявності
секретів `WINDOWS_CERTIFICATE` і `WINDOWS_CERTIFICATE_PASSWORD`.
