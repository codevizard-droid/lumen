# Зараз (виконано)

- [x] Черга завантажень (Download Queue)
- [x] Продовження завантажень (Resume Downloads)
- [x] Двигун довіри джерел — `Official` / `Verified` / `Community`
- [x] File-first згруповані результати (плитки, джерела за рівнем довіри)
- [x] Офіційний каталог вендорів для популярних програм (Chrome, Firefox, Telegram, 7-Zip)
- [x] Вбудований BitTorrent-клієнт (`librqbit`) для завантаження торентів за магнет-посиланням
- [x] Платформний центр драйверів: Microsoft Update Catalog на Windows, пакети дистрибутивів (Arch, Debian/Ubuntu, Fedora) на Linux; встановлення драйвера на Linux із підтвердженням через pkexec або термінал
- [x] Збереження історії, налаштувань, завдань завантажень і торентів у SQLite (SQLx-міграції); відновлення активних завантажень після перезапуску, підтвердження скасування та видалення завершених записів

# Наступне в черзі (виконано)

- [x] SourceForge provider (`Verified`)
- [x] Softpedia provider (`Verified`)
- [x] Winget provider (`Official`)
- [x] Flathub provider (`Official`)

# Майбутнє

- [x] Update Detection (виявлення оновлень сторонніх програм: pacman / checkupdates + AUR, APT, DNF, Zypper, Flatpak, Snap на Linux та Winget на Windows; вкладка «Оновлення»)
- [x] Software Inventory (інвентар встановленого програмного забезпечення: pacman/AUR, DPKG, RPM, Flatpak, Snap на Linux та Uninstall-реєстр Windows; вкладка «Встановлені»)
- [x] Auto Updates (автооновлення Lumen через Minisign + `tauri-plugin-updater`: перевірка під час запуску та в Налаштуваннях, прогрес, перезапуск, `latest.json` і `.sig` у релізі; активується після публічного доступу до релізів або через дзеркало)
- [ ] Windows-встановлення драйверів із центру драйверів (UAC + `pnputil`/`expand`; окремий ADR)
- [ ] Політика перевірки (хеші, підписи, репутація) перед M4
- [ ] Відкрити репозиторій або налаштувати публічне дзеркало релізів для автооновлення
