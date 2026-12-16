import { AnimatePresence, motion } from "framer-motion";
import {
  Download,
  FolderOpen,
  HardDrive,
  Loader2,
  RefreshCw,
  Save,
  SlidersHorizontal,
  Upload,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { cn } from "../lib/utils";
import { t, type Language } from "../lib/i18n";

interface Settings {
  download_dir: string;
  concurrent_downloads: number;
  theme: string;
  language: string;
  auto_open_downloads: boolean;
}

interface Props {
  isOpen: boolean;
  onClose: () => void;
  currentDownloadDir: string;
  onDownloadDirChange: (dir: string) => void;
  onCheckUpdate: () => Promise<void>;
  lang: Language;
}

export function SettingsDialog({
  isOpen,
  onClose,
  currentDownloadDir,
  onDownloadDirChange,
  onCheckUpdate,
  lang,
}: Props) {
  const [settings, setSettings] = useState<Settings>({
    download_dir: currentDownloadDir,
    concurrent_downloads: 3,
    theme: "system",
    language: "en",
    auto_open_downloads: false,
  });
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [importing, setImporting] = useState(false);
  const [appVersion, setAppVersion] = useState("");
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [message, setMessage] = useState<{ type: "success" | "error"; text: string } | null>(null);

  useEffect(() => {
    if (isOpen) {
      loadSettings();
    }
  }, [isOpen]);

  const loadSettings = async () => {
    setLoading(true);
    invoke<string>("get_lumen_version").then(setAppVersion).catch(() => {});
    try {
      // Use batch get all settings for better performance
      const allSettings = await invoke<Record<string, string>>("db_get_all_settings");
      
      const keys = ["download_dir", "concurrent_downloads", "theme", "language", "auto_open_downloads"] as const;
      for (const key of keys) {
        const value = allSettings[key];
        if (value !== undefined) {
          setSettings((prev) => ({
            ...prev,
            [key]: key === "concurrent_downloads" ? parseInt(value, 10) :
                   key === "auto_open_downloads" ? value === "true" : value,
          }));
        }
      }
      // Also load download dir from default_download_dir command if not set
      if (!allSettings.download_dir) {
        const defaultDir = await invoke<string>("default_download_dir");
        setSettings((prev) => ({ ...prev, download_dir: defaultDir || prev.download_dir }));
      }
    } catch (e) {
      console.error("Failed to load settings:", e);
    } finally {
      setLoading(false);
    }
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      const entries: [string, string][] = [
        ["download_dir", settings.download_dir],
        ["concurrent_downloads", String(settings.concurrent_downloads)],
        ["theme", settings.theme],
        ["language", settings.language],
        ["auto_open_downloads", String(settings.auto_open_downloads)],
      ];
      
      for (const [key, value] of entries) {
        await invoke("db_set_setting", { key, value });
      }

      // Also update the download dir in the downloader
      await invoke("set_download_dir", { dir: settings.download_dir });
      
      onDownloadDirChange(settings.download_dir);
      setMessage({ type: "success", text: t("settings.saved", lang) });
    } catch (e) {
      setMessage({ type: "error", text: t("settings.error_save", lang) });
    } finally {
      setSaving(false);
    }
  };

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    try {
      await onCheckUpdate();
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleSelectFolder = async () => {
    try {
      const dir = await openDialog({
        directory: true,
        title: t("settings.browse", lang),
        defaultPath: settings.download_dir || undefined,
      });
      if (dir) {
        setSettings((prev) => ({ ...prev, download_dir: dir }));
      }
    } catch (e) {
      console.error("Failed to select folder:", e);
    }
  };

  const handleExport = async () => {
    setExporting(true);
    try {
      // Get all settings from database
      const allSettings = await invoke<Record<string, string>>("db_get_all_settings");
      
      const exportData = {
        version: 1,
        exportedAt: new Date().toISOString(),
        settings: allSettings,
      };
      
      const fileName = `lumen-settings-${new Date().toISOString().split("T")[0]}.json`;
      
      const filePath = await saveDialog({
        defaultPath: fileName,
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      
      if (filePath) {
        // We need to write the file - use invoke to write via backend
        await invoke("write_file", { path: filePath, content: JSON.stringify(exportData, null, 2) });
        setMessage({ type: "success", text: t("settings.saved", lang) });
      }
    } catch (e) {
      setMessage({ type: "error", text: String(e) });
    } finally {
      setExporting(false);
    }
  };

  const handleImport = async () => {
    setImporting(true);
    try {
      const filePath = await openDialog({
        filters: [{ name: "JSON", extensions: ["json"] }],
        title: t("settings.import", lang),
      });
      
      if (!filePath) return;
      
      const content = await invoke<string>("read_file", { path: filePath });
      const data = JSON.parse(content);
      
      if (!data.settings || typeof data.settings !== "object") {
        throw new Error("Invalid settings file format");
      }
      
      // Apply imported settings
      for (const [key, value] of Object.entries(data.settings)) {
        await invoke("db_set_setting", { key, value: String(value) });
      }
      
      // Reload settings
      await loadSettings();
      onDownloadDirChange(data.settings.download_dir || "");
      
      setMessage({ type: "success", text: t("settings.saved", lang) });
    } catch (e) {
      setMessage({ type: "error", text: String(e) });
    } finally {
      setImporting(false);
    }
  };

  const handleReset = async () => {
    setSettings({
      download_dir: "",
      concurrent_downloads: 3,
      theme: "system",
      language: "uk",
      auto_open_downloads: false,
    });
  };

  if (!isOpen) return null;

  return (
    <AnimatePresence>
      <div className="fixed inset-0 z-[70] flex items-center justify-center p-4">
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onClick={onClose}
          className="absolute inset-0 bg-black/65 backdrop-blur-sm"
        />
        <motion.div
          initial={{ opacity: 0, scale: 0.95, y: 16 }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          exit={{ opacity: 0, scale: 0.96, y: 8 }}
          transition={{ type: "spring", stiffness: 320, damping: 28 }}
          className="relative flex max-h-[90vh] w-full max-w-md flex-col overflow-hidden rounded-2xl border border-white/10 bg-surface-2 shadow-2xl shadow-black/60"
        >
          {/* Header */}
          <div className="flex items-center justify-between border-b border-white/[0.06] px-5 py-4">
            <div className="flex items-center gap-2">
              <div className="flex h-8 w-8 items-center justify-center rounded-xl border border-white/[0.06] bg-surface/50">
                <SlidersHorizontal className="h-5 w-5 text-purple" />
              </div>
              <h3 className="text-base font-semibold text-text">{t("settings.title", lang)}</h3>
            </div>
            <button
              onClick={onClose}
              className="rounded-lg p-1.5 text-muted transition-colors hover:bg-white/5 hover:text-text"
              aria-label="Close"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          {/* Content */}
          <div className="thin-scroll flex-1 overflow-y-auto p-5 space-y-6">
            {message && (
              <motion.div
                initial={{ opacity: 0, y: -10 }}
                animate={{ opacity: 1, y: 0 }}
                className={cn(
                  "rounded-xl border p-3 text-sm flex items-center gap-2",
                  message.type === "success"
                    ? "border-green/30 bg-green/10 text-green"
                    : "border-red/30 bg-red/10 text-red"
                )}
              >
                {message.text}
              </motion.div>
            )}

            {/* Download Directory */}
            <div className="space-y-3">
              <label className="flex items-center justify-between text-sm">
                <span className="font-medium text-text">{t("settings.download_dir", lang)}</span>
                <span className="text-[11px] text-muted">
                  {settings.download_dir || t("settings.download_dir_desc", lang)}
                </span>
              </label>
              <div className="flex items-center gap-2">
                <div className="flex-1 rounded-xl border border-white/[0.06] bg-surface/50 px-3 py-2 text-sm text-text truncate">
                  {settings.download_dir || t("settings.download_dir_desc", lang)}
                </div>
                <button
                  onClick={handleSelectFolder}
                  disabled={loading || saving}
                  className="flex items-center gap-1.5 rounded-xl border border-white/10 px-3 py-2 text-sm font-medium text-muted transition-colors hover:bg-white/5 hover:text-text"
                >
                  <FolderOpen className="h-4 w-4" />
                  {t("settings.browse", lang)}
                </button>
              </div>
              <p className="text-[11px] text-muted">
                {t("settings.download_dir_desc", lang)}
              </p>
            </div>

            {/* Concurrent Downloads */}
            <div className="space-y-3">
              <label className="flex items-center justify-between text-sm">
                <span className="font-medium text-text">{t("settings.concurrent", lang)}</span>
                <span className="text-[11px] text-muted">{settings.concurrent_downloads}</span>
              </label>
              <input
                type="range"
                min="1"
                max="8"
                value={settings.concurrent_downloads}
                onChange={(e) => {
                  const val = Number(e.target.value);
                  setSettings((prev) => ({ ...prev, concurrent_downloads: val }));
                  // Apply immediately to backend
                  invoke("set_concurrency", { limit: val }).catch(console.error);
                }}
                className="w-full accent-purple"
              />
              <p className="text-[11px] text-muted">
                {t("settings.concurrent_desc", lang)}
              </p>
            </div>

            {/* Theme */}
            <div className="space-y-3">
              <label className="text-sm font-medium text-text">{t("settings.theme", lang)}</label>
              <div className="flex gap-2">
                {["system", "dark", "light"].map((theme) => (
                  <button
                    key={theme}
                    onClick={() => setSettings((prev) => ({ ...prev, theme }))}
                    className={cn(
                      "flex-1 rounded-xl border px-3 py-2 text-sm font-medium transition-colors",
                      settings.theme === theme
                        ? "border-purple bg-purple/10 text-purple"
                        : "border-white/[0.06] bg-surface/50 text-text hover:bg-white/5"
                    )}
                  >
                    {theme.charAt(0).toUpperCase() + theme.slice(1)}
                  </button>
                ))}
              </div>
            </div>

            {/* Language */}
            <div className="space-y-3">
              <label className="text-sm font-medium text-text">{t("settings.language", lang)}</label>
              <select
                value={settings.language}
                onChange={(e) => setSettings((prev) => ({ ...prev, language: e.target.value as Language }))}
                className="w-full rounded-xl border border-white/10 bg-surface/50 px-3 py-2 text-sm text-text"
              >
                <option value="en">{t("lang.en", lang)}</option>
                <option value="uk">{t("lang.uk", lang)}</option>
                <option value="ru">{t("lang.ru", lang)}</option>
              </select>
            </div>

            {/* Auto-open downloads */}
            <div className="space-y-3">
              <label className="flex items-center justify-between text-sm">
                <span className="font-medium text-text">{t("settings.auto_open", lang)}</span>
                <button
                  onClick={() => setSettings((prev) => ({ ...prev, auto_open_downloads: !prev.auto_open_downloads }))}
                  className={cn(
                    "relative h-6 w-11 rounded-full transition-colors",
                    settings.auto_open_downloads
                      ? "bg-purple"
                      : "bg-white/10"
                  )}
                >
                  <motion.div
                    animate={{ x: settings.auto_open_downloads ? 22 : 2 }}
                    className="absolute top-0.5 left-0.5 h-5 w-5 rounded-full bg-white shadow"
                    transition={{ type: "spring", stiffness: 320, damping: 28 }}
                  />
                </button>
              </label>
              <p className="text-[11px] text-muted">
                {t("settings.auto_open_desc", lang)}
              </p>
            </div>

            {/* Lumen updates */}
            <div className="space-y-3">
              <label className="text-sm font-medium text-text">{t("settings.updates", lang)}</label>
              <div className="flex items-center justify-between gap-3 rounded-xl border border-white/[0.06] bg-surface/50 px-3 py-2">
                <span className="text-xs text-muted">
                  {appVersion
                    ? t("settings.app_version", lang, { version: appVersion })
                    : t("settings.updates_desc", lang)}
                </span>
                <button
                  onClick={handleCheckUpdate}
                  disabled={checkingUpdate || loading || saving}
                  className="flex shrink-0 items-center gap-1.5 rounded-lg border border-white/10 px-2.5 py-1.5 text-xs font-medium text-muted transition-colors hover:bg-white/5 hover:text-text disabled:cursor-not-allowed disabled:opacity-50"
                >
                  <RefreshCw className={cn("h-3.5 w-3.5", checkingUpdate && "animate-spin")} />
                  {checkingUpdate
                    ? t("settings.checking_updates", lang)
                    : t("settings.check_updates", lang)}
                </button>
              </div>
              <p className="text-[11px] text-muted">
                {t("settings.updates_desc", lang)}
              </p>
            </div>

            {/* Danger zone */}
            <div className="pt-4 border-t border-white/[0.06] space-y-3">
              <h4 className="text-sm font-medium text-red">{t("settings.reset", lang)}</h4>
              <button
                onClick={handleReset}
                className="w-full flex items-center justify-center gap-2 rounded-xl border border-red/30 bg-red/10 px-4 py-2 text-sm font-medium text-red transition-colors hover:bg-red/20"
              >
                <HardDrive className="h-4 w-4" />
                {t("settings.reset", lang)}
              </button>
              <p className="text-[11px] text-muted text-center">
                {t("settings.reset_desc", lang)}
              </p>
            </div>
          </div>

          {/* Actions */}
          <div className="flex items-center justify-between border-t border-white/[0.06] px-5 py-4">
            <div className="flex items-center gap-2">
              <button
                onClick={handleExport}
                disabled={exporting || loading || saving}
                className="flex items-center gap-1.5 rounded-xl border border-white/10 px-4 py-2 text-sm font-medium text-muted transition-colors hover:bg-white/5 hover:text-text disabled:opacity-50 disabled:cursor-not-allowed"
                title={t("settings.export", lang)}
              >
                {exporting ? (
                  <Loader2 className="h-4 w-4 animate-spin" />
                ) : (
                  <>
                    <Download className="h-4 w-4" />
                    {t("settings.export", lang)}
                  </>
                )}
              </button>
              <button
                onClick={handleImport}
                disabled={importing || loading || saving}
                className="flex items-center gap-1.5 rounded-xl border border-white/10 px-4 py-2 text-sm font-medium text-muted transition-colors hover:bg-white/5 hover:text-text disabled:opacity-50 disabled:cursor-not-allowed"
                title={t("settings.import", lang)}
              >
                {importing ? (
                  <Loader2 className="h-4 w-4 animate-spin" />
                ) : (
                  <>
                    <Upload className="h-4 w-4" />
                    {t("settings.import", lang)}
                  </>
                )}
              </button>
            </div>
            <div className="flex items-center gap-2">
              <button
                onClick={onClose}
                className="flex items-center gap-1.5 rounded-xl border border-white/10 px-4 py-2 text-sm font-medium text-muted transition-colors hover:bg-white/5 hover:text-text"
              >
                {t("app.cancel", lang)}
              </button>
              <button
                onClick={handleSave}
                disabled={saving}
                className="flex items-center gap-1.5 rounded-xl bg-gradient-to-r from-purple/90 to-blue/90 px-4 py-2 text-sm font-medium text-bg shadow-md shadow-purple/10 hover:brightness-110 disabled:opacity-50 disabled:cursor-not-allowed"
              >
                {saving ? (
                  <>
                    <Loader2 className="h-4 w-4 animate-spin" />
                    {t("app.save", lang)}...
                  </>
                ) : (
                  <>
                    <Save className="h-4 w-4" />
                    {t("app.save", lang)}
                  </>
                )}
              </button>
            </div>
          </div>
        </motion.div>
      </div>
    </AnimatePresence>
  );
}