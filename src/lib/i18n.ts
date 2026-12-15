export type Language = "en" | "uk" | "ru";

export const translations: Record<Language, Record<string, string>> = {
  en: {
    // App shell
    "app.name": "Lumen",
    "app.tagline": "Universal Search",
    "app.subtitle": "Find a file, not a website",
    "app.subtitle_desc": "Search for an app, document or media file. Lumen finds the best sources and downloads the file directly into the app.",
    "app.no_results": "No files found",
    "app.no_results_desc": "Try a different file name, or switch to the All category.",
    "app.results": "Results",
    "app.showing": "Showing {count} of {total}",
    "app.settings": "Settings",
    "app.downloads": "Downloads",
    "app.back": "Back to file search",
    "app.close": "Close",
    "app.save": "Save Settings",
    "app.cancel": "Cancel",

    // Search
    "search.placeholder": "Search for apps, files, media...",
    "search.button": "Find files",
    "search.loading": "Searching...",

    // Categories
    "cat.all": "All",
    "cat.apps": "Apps",
    "cat.media": "Media",
    "cat.documents": "Documents",
    "cat.archives": "Archives",
    "cat.executables": "Executables",
    "cat.torrents": "Torrents",
    "cat.drivers": "Drivers",

    // Groups
    "group.product": "Best match",
    "group.similar": "Similar products",
    "group.extensions": "Extensions & add-ons",
    "group.fork": "Forks",

    // Sources / Trust
    "source.official": "Official",
    "source.verified": "Verified",
    "source.community": "Community",
    "source.status.ok": "OK ({count})",
    "source.status.timeout": "Timeout",
    "source.status.error": "Error",

    // Driver center
    "drivers.title": "Driver Center",
    "drivers.subtitle": "Search by Hardware ID",
    "drivers.desc": "Direct download of official and vendor drivers (Microsoft Update Catalog, direct packages) without leaving the app.",
    "drivers.manual": "Enter Hardware ID",
    "drivers.unknown": "Unrecognized ({count})",
    "drivers.all": "All Devices ({count})",
    "drivers.search_button": "Find driver",
    "drivers.check_update": "Check for updates",
    "drivers.current_version": "Current version:",
    "drivers.no_problem": "No unrecognized devices found",
    "drivers.no_problem_desc": "All detected system components are working properly or already have drivers installed.",
    "drivers.no_drivers": "No drivers found for this Hardware ID.",
    "drivers.download": "Download to app",
    "drivers.refresh": "Refresh",

    // Settings
    "settings.title": "Settings",
    "settings.download_dir": "Download Directory",
    "settings.download_dir_desc": "Files will be saved to this folder. Leave empty to use system default.",
    "settings.browse": "Browse",
    "settings.concurrent": "Concurrent Downloads",
    "settings.concurrent_desc": "Maximum number of simultaneous downloads.",
    "settings.theme": "Theme",
    "settings.language": "Language",
    "settings.auto_open": "Auto-open Downloads Folder",
    "settings.auto_open_desc": "Automatically open the downloads folder when a download completes.",
    "settings.reset": "Reset All Settings",
    "settings.reset_desc": "This will reset all settings to their defaults.",
    "settings.saved": "Settings saved",
    "settings.export": "Export",
    "settings.import": "Import",
    "settings.error_save": "Failed to save settings",

    // Downloads
    "downloads.title": "Downloads",
    "downloads.no_downloads": "No downloads yet",
    "downloads.no_downloads_desc": "Search for something and hit Download.",
    "downloads.saved_to": "Saved to",
    "downloads.starting": "Starting...",
    "downloads.completed": "Completed",
    "downloads.paused": "Paused",
    "downloads.failed": "Failed",
    "downloads.resume": "Resume",
    "downloads.show_file": "Show file",
    "downloads.cancel": "Cancel",
    "downloads.torrent": "Torrent",
    "downloads.details": "Details",
    "downloads.peers": "peers",
    "downloads.copy_magnet": "Copy magnet",
    "downloads.download": "Download",

    // Risk / Security
    "risk.danger.title": "Potentially unsafe file",
    "risk.danger.desc": "This file may be unsafe. Are you sure you want to download it?",
    "risk.confirm": "Download anyway",

    // Language names
    "lang.en": "English",
    "lang.uk": "Українська",
    "lang.ru": "Русский",
  },
  uk: {
    // App shell
    "app.name": "Lumen",
    "app.tagline": "Універсальний пошук",
    "app.subtitle": "Знайди файл, а не веб-сайт",
    "app.subtitle_desc": "Шукай програму, документ або медіа-файл. Lumen знаходить найкращі джерела і завантажує файл прямо в додаток.",
    "app.no_results": "Файлів не знайдено",
    "app.no_results_desc": "Спробуйте інше ім'я файлу або перейдіть до категорії «Усе».",
    "app.results": "Результати",
    "app.showing": "Показано {count} з {total}",
    "app.settings": "Налаштування",
    "app.downloads": "Завантаження",
    "app.back": "Назад до пошуку файлів",
    "app.close": "Закрити",
    "app.save": "Зберегти налаштування",
    "app.cancel": "Скасувати",

    // Search
    "search.placeholder": "Шукати програми, файли, медіа...",
    "search.button": "Знайти файли",
    "search.loading": "Пошук...",

    // Categories
    "cat.all": "Усе",
    "cat.apps": "Програми",
    "cat.media": "Медіа",
    "cat.documents": "Документи",
    "cat.archives": "Архіви",
    "cat.executables": "Виконавчі файли",
    "cat.torrents": "Торренти",
    "cat.drivers": "Драйвери",

    // Groups
    "group.product": "Найкраще співпадіння",
    "group.similar": "Схожі продукти",
    "group.extensions": "Розширення та додатки",
    "group.fork": "Форки",

    // Sources / Trust
    "source.official": "Офіційне",
    "source.verified": "Перевірене",
    "source.community": "Спільнота",
    "source.status.ok": "OK ({count})",
    "source.status.timeout": "Тайм-аут",
    "source.status.error": "Помилка",

    // Driver center
    "drivers.title": "Центр драйверів",
    "drivers.subtitle": "Пошук за ІД обладнання",
    "drivers.desc": "Пряме завантаження офіційних та вендорських драйверів (Microsoft Update Catalog, прямі пакети) без виходу з додатка.",
    "drivers.manual": "Введення ІД обладнання",
    "drivers.unknown": "Нерозпізнані ({count})",
    "drivers.all": "Всі пристрої ({count})",
    "drivers.search_button": "Знайти драйвер",
    "drivers.check_update": "Перевірити оновлення",
    "drivers.current_version": "Поточна версія:",
    "drivers.no_problem": "Нерозпізнаних пристроїв не знайдено",
    "drivers.no_problem_desc": "Всі виявлені компоненти системи працюють належним чином або вже мають встановлені драйвери.",
    "drivers.no_drivers": "Драйверів для даного ІД обладнання не знайдено.",
    "drivers.download": "Завантажити в додаток",
    "drivers.refresh": "Оновити",

    // Settings
    "settings.title": "Налаштування",
    "settings.download_dir": "Тека завантажень",
    "settings.download_dir_desc": "Файли будуть збережені в цю теку. Залиште порожнім для використання системної за замовчуванням.",
    "settings.browse": "Огляд",
    "settings.concurrent": "Одногочасні завантаження",
    "settings.concurrent_desc": "Максимальна кількість одночасних завантажень.",
    "settings.theme": "Тема",
    "settings.language": "Мова",
    "settings.auto_open": "Автоматично відкривати теку завантажень",
    "settings.auto_open_desc": "Автоматично відкривати теку завантажень після завершення завантаження.",
    "settings.reset": "Скинути всі налаштування",
    "settings.reset_desc": "Будуть скинуті всі налаштування до значень за замовчуванням.",
    "settings.saved": "Налаштування збережено",
    "settings.export": "Експорт",
    "settings.import": "Імпорт",
    "settings.error_save": "Помилка збереження налаштувань",

    // Downloads
    "downloads.title": "Завантаження",
    "downloads.no_downloads": "Завантажень ще немає",
    "downloads.no_downloads_desc": "Знайдіть щось і натисніть Завантажити.",
    "downloads.saved_to": "Збережено в",
    "downloads.starting": "Початок...",
    "downloads.completed": "Завершено",
    "downloads.paused": "Призупинено",
    "downloads.failed": "Помилка",
    "downloads.resume": "Продовжити",
    "downloads.show_file": "Показати файл",
    "downloads.cancel": "Скасувати",
    "downloads.torrent": "Торрент",
    "downloads.details": "Деталі",
    "downloads.peers": "парів",

    // Risk / Security
    "risk.danger.title": "Потенційно небезпечний файл",
    "risk.danger.desc": "Цей файл може бути небезпечним. Ви впевнені, що хочете завантажити його?",
    "risk.confirm": "Завантажити mimo",

    // Language names
    "lang.en": "English",
    "lang.uk": "Українська",
    "lang.ru": "Русский",
  },
  ru: {
    // App shell
    "app.name": "Lumen",
    "app.tagline": "Универсальный поиск",
    "app.subtitle": "Найдите файл, а не веб-сайт",
    "app.subtitle_desc": "Ищите программу, документ или медиа-файл. Lumen находит лучшие источники и загружает файл напрямую в приложение.",
    "app.no_results": "Файлов не найдено",
    "app.no_results_desc": "Попробуйте другое имя файла или перейдите в категорию «Все».",
    "app.results": "Результаты",
    "app.showing": "Показано {count} из {total}",
    "app.settings": "Настройки",
    "app.downloads": "Загрузки",
    "app.back": "Назад к поиску файлов",
    "app.close": "Закрыть",
    "app.save": "Сохранить настройки",
    "app.cancel": "Отмена",

    // Search
    "search.placeholder": "Поиск программ, файлов, медиа...",
    "search.button": "Найти файлы",
    "search.loading": "Поиск...",

    // Categories
    "cat.all": "Все",
    "cat.apps": "Программы",
    "cat.media": "Медиа",
    "cat.documents": "Документы",
    "cat.archives": "Архивы",
    "cat.executables": "Исполняемые файлы",
    "cat.torrents": "Торренты",
    "cat.drivers": "Драйверы",

    // Groups
    "group.product": "Лучшее совпадение",
    "group.similar": "Похожие продукты",
    "group.extensions": "Расширения и дополнения",
    "group.fork": "Форки",

    // Sources / Trust
    "source.official": "Официальное",
    "source.verified": "Проверенное",
    "source.community": "Сообщество",
    "source.status.ok": "OK ({count})",
    "source.status.timeout": "Тайм-аут",
    "source.status.error": "Ошибка",

    // Driver center
    "drivers.title": "Центр драйверов",
    "drivers.subtitle": "Поиск по ID оборудования",
    "drivers.desc": "Прямое скачивание официальных и вендорских драйверов (Microsoft Update Catalog, прямые пакеты) без выхода из приложения.",
    "drivers.manual": "Ввод ID оборудования",
    "drivers.unknown": "Неизвестные ({count})",
    "drivers.all": "Все устройства ({count})",
    "drivers.search_button": "Найти драйвер",
    "drivers.check_update": "Проверить обновления",
    "drivers.current_version": "Текущая версия:",
    "drivers.no_problem": "Неизвестных устройств не найдено",
    "drivers.no_problem_desc": "Все обнаруженные компоненты системы работают исправно или уже имеют установленные драйверы.",
    "drivers.no_drivers": "Драйверов для данного ID оборудования не найдено.",
    "drivers.download": "Скачать в приложение",
    "drivers.refresh": "Обновить",

    // Settings
    "settings.title": "Настройки",
    "settings.download_dir": "Папка загрузок",
    "settings.download_dir_desc": "Файлы будут сохранены в эту папку. Оставьте пустым для использования системной по умолчанию.",
    "settings.browse": "Обзор",
    "settings.concurrent": "Одновременные загрузки",
    "settings.concurrent_desc": "Максимальное количество одновременных загрузок.",
    "settings.theme": "Тема",
    "settings.language": "Язык",
    "settings.auto_open": "Автоматически открывать папку загрузок",
    "settings.auto_open_desc": "Автоматически открывать папку загрузок после завершения загрузки.",
    "settings.reset": "Сбросить все настройки",
    "settings.reset_desc": "Все настройки будут сброшены к значениям по умолчанию.",
    "settings.saved": "Настройки сохранены",
    "settings.export": "Экспорт",
    "settings.import": "Импорт",
    "settings.error_save": "Ошибка сохранения настроек",

    // Downloads
    "downloads.title": "Загрузки",
    "downloads.no_downloads": "Загрузок еще нет",
    "downloads.no_downloads_desc": "Найдите что-то и нажмите Скачать.",
    "downloads.saved_to": "Сохранено в",
    "downloads.starting": "Начало...",
    "downloads.completed": "Завершено",
    "downloads.paused": "Приостановлено",
    "downloads.failed": "Ошибка",
    "downloads.resume": "Продолжить",
    "downloads.show_file": "Показать файл",
    "downloads.cancel": "Отмена",
    "downloads.torrent": "Торрент",
    "downloads.details": "Подробности",
    "downloads.peers": "пиров",

    // Risk / Security
    "risk.danger.title": "Потенциально небезопасный файл",
    "risk.danger.desc": "Этот файл может быть небезопасным. Вы уверены, что хотите скачать его?",
    "risk.confirm": "Скачать mimo",

    // Language names
    "lang.en": "English",
    "lang.uk": "Українська",
    "lang.ru": "Русский",
  },
};

export function t(key: string, lang: Language = "uk", params?: Record<string, string | number>): string {
  const text = translations[lang]?.[key] ?? translations["en"][key] ?? key;
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (_match, param) => String(params[param] ?? ""));
}