# Lumen — Slint spike (Етап 0 нативного GUI-перепису)

Прототип нативного інтерфейсу Lumen на [Slint](https://slint.dev) 1.19:
жодного WebView, HTML, CSS чи JavaScript. Перевіряє ключові можливості
перед початком Етапу 1 (див. `docs/adr/ADR-015-native-rust-gui.md` та
`docs/ROADMAP.md`).

## Що демонструє

- Пастельна тема, шапка з логотипом-зіркою (той самий SVG-шлях, що в
  `Installers/linux/lumen.svg`), поле пошуку, пігулки категорій, hero-блок.
- Плитка результату з hover-підняттям (анімація `y`, фону, рамки, тіні) та
  анімованою смугою прогресу завантаження (клік по плитці, кнопка Download
  або Enter у полі пошуку).
- Анімація запуску: контент з'являється з fade + зсувом.
- Локалізація en / uk / ru перемиканням `lang` (кнопка EN / UK / RU;
  `SPIKE_LANG=0|1|2` для стартової мови).
- Вбудований шрифт Noto Sans Regular/Bold (OFL) через `import "...ttf"` у
  Slint — кирилиця рендериться однаково на всіх платформах.

## Запуск

```bash
cd spike/slint-ui
cargo run            # debug
cargo run --release  # release
```

На Linux потрібні звичайні dev-пакети для winit/OpenGL (X11/Wayland,
libxkbcommon, EGL/GL). WebKitGTK/GTK **не потрібні**.

## Результати перевірки (Linux, Hyprland/Wayland, 2026-12-20)

- Вікно відкривається, рендериться нативно; скріншоти в `/tmp/slint-*.png`
  (сесія): тема, зірка, шапка, пошук, hero, плитка, прогрес.
- Введення кирилиці через `wtype` («Пошук файлів, Lumen», «знайти
  драйвери») працює; текст редагується, Enter запускає анімацію прогресу.
- Перемикання мови показує українські тексти без обрізання й без
  відсутніх гліфів (Noto Sans).
- `ldd` release-бінарника: лише `libc`, `libm`, `libgcc_s`, `fontconfig`,
  `freetype`, `expat`, `zlib`, `libpng`, `brotli` — **жодного WebKit/GTK**.
- Розмір: release 29 МБ, зі `strip` — 22 МБ (поточний Tauri-бінарник
  21.4 МБ + системний WebKitGTK 4.1). Debug — 360 МБ.

## Що ще перевірити до закриття Етапу 0

- [ ] X11-сесія (XWayland або чистий X11): вікно, GL-рендер, введення.
- [ ] Windows 10/11: збірка й запуск, шрифт, введення кирилиці.
- [ ] IME/складні розкладки на Linux і Windows (у spike — лише `wtype`).
- [ ] Встановлення `xdg_app_id`/класу вікна для Wayland (у spike
      `class` порожній; для трею/правил вікон знадобиться у Етапі 2).
- [ ] Висновок: чи немає блокерів для Етапу 1.

## Уроки для Етапу 2

- У `HorizontalLayout` властивість `alignment` — це вирівнювання по
  головній осі (як `justify-content`), а поперечна — `cross-axis-alignment`.
  Для вертикального центрування елементів у рядку потрібен саме
  `cross-axis-alignment: center`.
- Абсолютно позиціоновані елементи з явними `width`/`height` без `x`/`y`
  можуть центруватися батьком — для смуги прогресу треба явні `x: 0; y: 0`.
- Шрифти підключаються компіляційно: `import "fonts/NotoSans-Regular.ttf";`
  (публічного `register_font_from_path` у Slint 1.19 немає без
  `unstable-fontique-012`).
- Для скріншот-тестів під Hyprland 0.57: `hyprctl dispatch
  "hl.dsp.window.move({ workspace = \"spike\", window = \"address:0x...\" })"`
  (старий синтаксис `dispatch togglefloating address:...` не працює).

## Ліцензія шрифту

`fonts/NotoSans-Regular.ttf`, `fonts/NotoSans-Bold.ttf` — Noto Sans,
SIL Open Font License 1.1. Для фінального застосунку додати повний текст
OFL у `NOTICE`/`About`.
