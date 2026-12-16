import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion, AnimatePresence } from "framer-motion";
import {
  Cpu,
  Search,
  AlertTriangle,
  HardDrive,
  Download,
  Info,
  RefreshCw,
  CheckCircle2,
  ChevronRight,
  Terminal,
  X,
} from "lucide-react";
import type { DeviceItem, DriverDetail, Platform, PlatformInfo } from "../lib/types";
import { riskLabel, riskStyles } from "../lib/utils";

interface Props {
  onDownload: (item: {
    title: string;
    url: string;
    source: string;
    hardwareId?: string;
  }) => void;
  /** Ask the backend for an install plan and open the confirmation (ADR-010). */
  onInstall: (hardwareId: string) => void;
  onClose: () => void;
}

/** The package file name, taken from the URL the backend resolved. */
function fileNameFor(driver: DriverDetail, platform: Platform): string {
  const url = driver.download_urls[0] ?? "";
  const raw = url.split("/").pop()?.split("?")[0] ?? "";
  let base = raw;
  try {
    base = decodeURIComponent(raw);
  } catch {
    // A malformed escape is not worth failing a download over.
  }
  if (base.includes(".")) return base;
  // The catalogue title is a product name, not a file name.
  return platform === "windows" ? `${driver.title}.cab` : driver.title;
}

const EXAMPLES: Record<Platform, string[]> = {
  windows: ["PCI\\VEN_8086&DEV_1901", "USB\\VID_046D&PID_C52B", "HDAUDIO\\FUNC_01"],
  // Only the proprietary NVIDIA module is a separate Linux package; AMD and
  // Intel graphics run on the in-kernel driver.
  linux: ["PCI\\VEN_10DE&DEV_1F95", "10DE"],
  macos: [],
  other: [],
};

export function DriverSearchPanel({ onDownload, onInstall, onClose }: Props) {
  const [platform, setPlatform] = useState<PlatformInfo | null>(null);
  const [hardwareId, setHardwareId] = useState("");
  const [devices, setDevices] = useState<DeviceItem[]>([]);
  const [loadingDevices, setLoadingDevices] = useState(false);
  const [searching, setSearching] = useState(false);
  const [drivers, setDrivers] = useState<DriverDetail[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [searchedId, setSearchedId] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<"manual" | "unknown" | "all">("manual");
  const [deviceSearch, setDeviceSearch] = useState("");
  const [selectedDriverInfo, setSelectedDriverInfo] = useState<DriverDetail | null>(null);

  // Load system devices
  const loadDevices = async () => {
    setLoadingDevices(true);
    setError(null);
    try {
      const list = await invoke<DeviceItem[]>("get_system_devices");
      setDevices(list);
    } catch (e) {
      console.error(e);
      setError("Не вдалося отримати список системних пристроїв: " + String(e));
    } finally {
      setLoadingDevices(false);
    }
  };

  useEffect(() => {
    invoke<PlatformInfo>("get_platform_info")
      .then(setPlatform)
      .catch((e) => console.error(e));
    loadDevices();
  }, []);

  const isWindows = platform?.platform === "windows";
  // ADR-010: automatic installation exists on Linux only, and only where the
  // backend knows the package manager.
  const canInstall = platform?.platform === "linux" && platform.available;
  const examples = platform ? EXAMPLES[platform.platform] : EXAMPLES.windows;
  const placeholder = isWindows
    ? "Введіть ІД обладнання (наприклад: PCI\\VEN_8086&DEV_1901 або VEN_10DE)..."
    : "Введіть PCI-ідентифікатор пристрою (наприклад: PCI\\VEN_10DE&DEV_1F95 або 10DE)...";

  const subtitle = !platform
    ? "Пошук драйверів для вашого обладнання"
    : platform.platform === "windows"
      ? "Пряме завантаження офіційних драйверів з Microsoft Update Catalog без виходу з додатка"
      : platform.platform === "linux"
        ? `Пакети з репозиторіїв вашого дистрибутива (${platform.driver_source}). Встановлення — у додатку, від імені адміністратора.`
        : `Центр драйверів не має джерела для платформи ${platform.platform_label}.`;

  const handleSearch = async (idToSearch?: string) => {
    const target = (idToSearch || hardwareId).trim();
    if (!target) return;
    setSearching(true);
    setError(null);
    setSearchedId(target);
    setDrivers([]);
    try {
      const results = await invoke<DriverDetail[]>("search_drivers", {
        hardwareId: target,
      });
      setDrivers(results);
      if (results.length === 0) {
        setError("Драйверів для даного Hardware ID не знайдено.");
      }
    } catch (e) {
      console.error(e);
      setError("Помилка при пошуку драйверів: " + String(e));
    } finally {
      setSearching(false);
    }
  };

  const unknownDevices = devices.filter((d) => d.is_problem);
  const filteredDevices = devices.filter(
    (d) =>
      d.name.toLowerCase().includes(deviceSearch.toLowerCase()) ||
      d.class.toLowerCase().includes(deviceSearch.toLowerCase()) ||
      d.hardware_ids.some((id) => id.toLowerCase().includes(deviceSearch.toLowerCase()))
  );

  return (
    <div className="relative mx-auto flex w-full max-w-4xl flex-col items-center">
      {/* Top bar with back button & title */}
      <div className="mb-6 flex w-full items-center justify-between border-b border-border/40 pb-4">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-purple/20 text-purple border border-purple/30">
            <Cpu className="h-5 w-5" />
          </div>
          <div>
            <h2 className="text-xl font-semibold text-text flex items-center gap-2">
              Центр пошуку драйверів
              <span className="rounded-full bg-blue/15 px-2.5 py-0.5 text-xs font-medium text-blue border border-blue/30">
                За ID обладнання
              </span>
            </h2>
            <p className="text-xs text-muted">{subtitle}</p>
          </div>
        </div>

        <button
          onClick={onClose}
          className="flex items-center gap-1.5 rounded-lg border border-border/50 bg-surface/50 px-3 py-1.5 text-xs text-muted transition hover:bg-surface hover:text-text"
        >
          <X className="h-4 w-4" />
          Назад до пошуку файлів
        </button>
      </div>

      {/* Tabs navigation for driver mode */}
      <div className="mb-6 flex w-full max-w-lg items-center justify-center gap-2 rounded-xl bg-surface/60 p-1 border border-border/40 backdrop-blur-sm">
        <button
          onClick={() => setActiveTab("manual")}
          className={`flex flex-1 items-center justify-center gap-2 rounded-lg py-2 text-xs font-medium transition ${
            activeTab === "manual"
              ? "bg-purple text-bg shadow-sm"
              : "text-muted hover:text-text"
          }`}
        >
          <Search className="h-3.5 w-3.5" />
          Введення Hardware ID
        </button>

        <button
          onClick={() => setActiveTab("unknown")}
          className={`flex flex-1 items-center justify-center gap-2 rounded-lg py-2 text-xs font-medium transition ${
            activeTab === "unknown"
              ? "bg-purple text-bg shadow-sm"
              : "text-muted hover:text-text"
          }`}
        >
          <AlertTriangle className="h-3.5 w-3.5" />
          Нерозпізнані ({unknownDevices.length})
        </button>

        <button
          onClick={() => setActiveTab("all")}
          className={`flex flex-1 items-center justify-center gap-2 rounded-lg py-2 text-xs font-medium transition ${
            activeTab === "all"
              ? "bg-purple text-bg shadow-sm"
              : "text-muted hover:text-text"
          }`}
        >
          <HardDrive className="h-3.5 w-3.5" />
          Всі пристрої ({devices.length})
        </button>
      </div>

      {/* Tab 1: Manual HWID Search */}
      {activeTab === "manual" && (
        <div className="w-full">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              handleSearch();
            }}
            className="relative flex w-full items-center"
          >
            <input
              type="text"
              value={hardwareId}
              onChange={(e) => setHardwareId(e.target.value)}
              placeholder={placeholder}
              className="w-full rounded-2xl border border-border/60 bg-surface/70 px-5 py-4 pl-12 pr-32 text-sm text-text placeholder-muted/60 shadow-lg backdrop-blur-md outline-none transition focus:border-purple/60 focus:ring-2 focus:ring-purple/20"
            />
            <Cpu className="absolute left-4 h-5 w-5 text-muted" />

            <button
              type="submit"
              disabled={searching || !hardwareId.trim()}
              className="absolute right-2 flex items-center gap-2 rounded-xl bg-gradient-to-r from-purple to-blue px-4 py-2.5 text-xs font-medium text-bg shadow-md transition hover:opacity-90 disabled:opacity-40"
            >
              {searching ? (
                <>
                  <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                  Пошук...
                </>
              ) : (
                <>
                  <Search className="h-3.5 w-3.5" />
                  Знайти драйвер
                </>
              )}
            </button>
          </form>

          {/* Quick suggestions */}
          <div className="mt-3 flex flex-wrap items-center gap-2 px-1 text-xs text-muted">
            {examples.length > 0 && (
              <span className="font-medium text-muted/80">Приклади форматів:</span>
            )}
            {examples.map((ex) => (
              <button
                key={ex}
                type="button"
                onClick={() => {
                  setHardwareId(ex);
                  handleSearch(ex);
                }}
                className="rounded-md border border-border/40 bg-surface/40 px-2 py-0.5 text-xs text-muted hover:border-purple/40 hover:text-purple"
              >
                {ex}
              </button>
            ))}
          </div>
        </div>
      )}

      {/* Tab 2: Unknown / Problem Devices */}
      {activeTab === "unknown" && (
        <div className="w-full rounded-2xl border border-border/50 bg-surface/40 p-4">
          <div className="mb-3 flex items-center justify-between">
            <span className="text-xs text-muted">
              {isWindows
                ? "Пристрої системи з відсутніми або пошкодженими драйверами (помилки диспетчера пристроїв)"
                : "Пристрої, до яких не прив'язано драйвер ядра"}
            </span>
            <button
              onClick={loadDevices}
              disabled={loadingDevices}
              className="flex items-center gap-1 text-xs text-purple hover:underline"
            >
              <RefreshCw className={`h-3 w-3 ${loadingDevices ? "animate-spin" : ""}`} />
              Оновити
            </button>
          </div>

          {unknownDevices.length === 0 ? (
            <div className="flex flex-col items-center justify-center py-8 text-center">
              <CheckCircle2 className="h-10 w-10 text-emerald-400 mb-2 opacity-80" />
              <p className="text-sm font-medium text-text">Нерозпізнаних пристроїв не знайдено</p>
              <p className="text-xs text-muted max-w-sm mt-1">
                Всі виявлені компоненти вашої системи працюють належним чином або вже мають встановлені драйвери.
              </p>
            </div>
          ) : (
            <div className="divide-y divide-border/30">
              {unknownDevices.map((dev, idx) => (
                <div key={idx} className="flex items-center justify-between py-3">
                  <div className="flex items-center gap-3">
                    <AlertTriangle className="h-5 w-5 text-amber-400 shrink-0" />
                    <div>
                      <h4 className="text-sm font-medium text-text">{dev.name}</h4>
                      <p className="text-xs text-muted">
                        {dev.class} • {dev.manufacturer}
                      </p>
                      <p className="mt-0.5 font-mono text-[11px] text-purple/80">
                        {dev.hardware_ids[0] || "ІД відсутній"}
                      </p>
                    </div>
                  </div>

                  {dev.hardware_ids.length > 0 && (
                    <button
                      onClick={() => {
                        setHardwareId(dev.hardware_ids[0]);
                        handleSearch(dev.hardware_ids[0]);
                      }}
                      className="flex items-center gap-1 rounded-lg bg-purple/15 border border-purple/30 px-3 py-1.5 text-xs font-medium text-purple hover:bg-purple/25"
                    >
                      Знайти драйвер
                      <ChevronRight className="h-3.5 w-3.5" />
                    </button>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Tab 3: All System Devices */}
      {activeTab === "all" && (
        <div className="w-full rounded-2xl border border-border/50 bg-surface/40 p-4">
          <div className="mb-3 flex items-center gap-3">
            <div className="relative flex-1">
              <input
                type="text"
                value={deviceSearch}
                onChange={(e) => setDeviceSearch(e.target.value)}
                placeholder="Фільтрувати пристрої за назвою чи класом (наприклад: Display, Realtek, USB)..."
                className="w-full rounded-xl border border-border/50 bg-surface px-3 py-2 pl-9 text-xs text-text placeholder-muted/60 outline-none focus:border-purple/50"
              />
              <Search className="absolute left-3 top-2.5 h-3.5 w-3.5 text-muted" />
            </div>

            <button
              onClick={loadDevices}
              disabled={loadingDevices}
              className="flex items-center gap-1 rounded-xl border border-border/50 bg-surface px-3 py-2 text-xs text-muted hover:text-text"
            >
              <RefreshCw className={`h-3 w-3 ${loadingDevices ? "animate-spin" : ""}`} />
              Оновити
            </button>
          </div>

          <div className="max-h-72 overflow-y-auto divide-y divide-border/20 pr-1">
            {filteredDevices.map((dev, idx) => (
              <div key={idx} className="flex items-center justify-between py-2.5 hover:bg-surface/30 px-2 rounded-lg transition">
                <div className="overflow-hidden pr-2">
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-medium text-text truncate">{dev.name}</span>
                    {dev.is_problem && (
                      <span className="rounded bg-amber-500/10 px-1.5 py-0.5 text-[10px] text-amber-400 border border-amber-500/20">
                        Потрібна дія
                      </span>
                    )}
                  </div>
                  <p className="text-[11px] text-muted truncate">
                    {dev.class} • {dev.manufacturer}
                  </p>
                  <p className="font-mono text-[10px] text-purple/70 truncate">
                    {dev.hardware_ids[0] || "ІД відсутній"}
                  </p>
                </div>

                {dev.hardware_ids.length > 0 && (
                  <button
                    onClick={() => {
                      setHardwareId(dev.hardware_ids[0]);
                      handleSearch(dev.hardware_ids[0]);
                    }}
                    className="shrink-0 flex items-center gap-1 rounded-lg bg-surface border border-border/60 px-2.5 py-1 text-xs text-muted hover:text-text hover:border-purple/40"
                  >
                    Пошук
                    <ChevronRight className="h-3 w-3" />
                  </button>
                )}
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Error message */}
      {error && (
        <div className="mt-4 flex w-full flex-col gap-1.5 rounded-xl border border-red-500/30 bg-red-500/10 p-4 text-xs text-red-300">
          <div className="flex items-center gap-2 font-medium">
            <AlertTriangle className="h-4 w-4 shrink-0 text-red-400" />
            <span>{error}</span>
          </div>
          <p className="text-[11px] text-red-200/70 pl-6">
            Порада: Спробуйте вибрати пристрій зі списку "Всі пристрої" нижче — система автоматично розпізнає потрібну частину ID (VEN_xxxx DEV_xxxx) та знайде сумісний пакет.
            {platform?.platform === "linux" && (
              <> На Linux окремий пакет має лише пропрієтарний драйвер NVIDIA; для AMD та Intel драйвер уже в ядрі — оновіть систему.</>
            )}
          </p>
        </div>
      )}

      {/* Results Section */}
      {searchedId && !searching && drivers.length > 0 && (
        <div className="mt-8 w-full">
          <div className="mb-3 flex items-center justify-between">
            <h3 className="text-sm font-medium text-text flex items-center gap-2">
              Знайдені драйвери ({drivers.length})
              <span className="text-xs font-normal text-muted">
                для <code className="font-mono text-purple">{searchedId}</code>
              </span>
            </h3>
            <span className="text-[11px] text-muted">Відсортовано за найкращою сумісністю</span>
          </div>

          <div className="space-y-3">
            {drivers.map((drv, idx) => {
              const isBestMatch = idx === 0;
              const directUrl = drv.download_urls[0];

              return (
                <div
                  key={drv.id}
                  className={`relative flex flex-col justify-between gap-3 rounded-2xl border p-4 transition backdrop-blur-sm ${
                    isBestMatch
                      ? "border-purple/50 bg-purple/5 shadow-lg shadow-purple/5"
                      : "border-border/60 bg-surface/50 hover:border-border"
                  }`}
                >
                  {isBestMatch && (
                    <div className="absolute -top-2.5 left-4 rounded-full bg-gradient-to-r from-purple to-blue px-2.5 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-bg">
                      Найкраща відповідність
                    </div>
                  )}

                  <div className="flex flex-col sm:flex-row sm:items-start justify-between gap-3 pt-1">
                    <div className="space-y-1">
                      <div className="flex items-center gap-2 flex-wrap">
                        <h4 className="text-sm font-semibold text-text">{drv.title}</h4>
                        <span className="rounded-md bg-emerald-500/15 border border-emerald-500/30 px-2 py-0.5 text-[10px] font-medium text-emerald-400">
                          {drv.trust === "official"
                            ? "Official"
                            : drv.trust === "verified"
                              ? "Verified"
                              : "Community"}{" "}
                          • {drv.source}
                        </span>
                        <span
                          className={`rounded-md border px-2 py-0.5 text-[10px] font-medium ${
                            riskStyles[drv.risk] ?? riskStyles.caution
                          }`}
                        >
                          {riskLabel(drv.risk, "uk")}
                        </span>
                      </div>

                      <div className="flex flex-wrap items-center gap-y-1 gap-x-3 text-xs text-muted">
                        {drv.version && drv.version !== "n/a" && (
                          <span>
                            Версія: <strong className="text-text/90">{drv.version}</strong>
                          </span>
                        )}
                        {drv.last_updated && (
                          <span>
                            Дата: <strong className="text-text/90">{drv.last_updated}</strong>
                          </span>
                        )}
                        {drv.size_str && (
                          <span>
                            Розмір: <strong className="text-text/90">{drv.size_str}</strong>
                          </span>
                        )}
                      </div>

                      <div className="flex flex-wrap items-center gap-1.5 pt-1">
                        <span className="rounded bg-surface/80 border border-border/40 px-2 py-0.5 text-[11px] text-muted">
                          {drv.products || (isWindows ? "Всі версії Windows" : "Linux")}
                        </span>
                        <span className="rounded bg-surface/80 border border-border/40 px-2 py-0.5 text-[11px] text-muted">
                          {drv.classification}
                        </span>
                      </div>
                    </div>

                    <div className="flex items-center gap-2 self-end sm:self-center shrink-0">
                      <button
                        onClick={() => setSelectedDriverInfo(drv)}
                        title="Детальна інформація та сумісність"
                        className="flex h-9 w-9 items-center justify-center rounded-xl border border-border/60 bg-surface text-muted transition hover:border-purple/50 hover:text-text"
                      >
                        <Info className="h-4 w-4" />
                      </button>

                      {directUrl ? (
                        <>
                          <button
                            onClick={() =>
                              onDownload({
                                title: fileNameFor(drv, platform?.platform ?? "other"),
                                url: directUrl,
                                source: drv.source,
                                // Only Linux can install; on other platforms the
                                // download is a plain file (ADR-010).
                                hardwareId: canInstall
                                  ? drv.hardware_id || searchedId || undefined
                                  : undefined,
                              })
                            }
                            className={`flex items-center gap-2 rounded-xl px-4 py-2 text-xs font-semibold shadow-md transition hover:opacity-90 ${
                              canInstall
                                ? "border border-border/60 bg-surface text-muted hover:text-text"
                                : "bg-gradient-to-r from-purple to-blue text-bg"
                            }`}
                          >
                            <Download className="h-3.5 w-3.5" />
                            {canInstall ? "Завантажити" : "Завантажити в додаток"}
                          </button>

                          {canInstall && (
                            <button
                              onClick={() =>
                                onInstall(drv.hardware_id || searchedId || "")
                              }
                              disabled={!(drv.hardware_id || searchedId)}
                              title="Завантажити (за потреби) і встановити від імені адміністратора"
                              className="flex items-center gap-2 rounded-xl bg-gradient-to-r from-purple to-blue px-4 py-2 text-xs font-semibold text-bg shadow-md transition hover:opacity-90 disabled:opacity-40"
                            >
                              <Terminal className="h-3.5 w-3.5" />
                              Встановити
                            </button>
                          )}
                        </>
                      ) : (
                        <span className="text-xs text-muted">Посилання готується</span>
                      )}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* Info Modal */}
      <AnimatePresence>
        {selectedDriverInfo && (
          <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm">
            <motion.div
              initial={{ opacity: 0, scale: 0.95 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.95 }}
              className="w-full max-w-lg rounded-2xl border border-border/80 bg-surface/95 p-6 shadow-2xl backdrop-blur-md"
            >
              <div className="flex items-center justify-between border-b border-border/40 pb-3">
                <div className="flex items-center gap-2">
                  <Info className="h-5 w-5 text-purple" />
                  <h3 className="font-semibold text-text">Інформація про драйвер</h3>
                </div>
                <button
                  onClick={() => setSelectedDriverInfo(null)}
                  className="rounded-lg p-1 text-muted hover:bg-surface/80 hover:text-text"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>

              <div className="mt-4 space-y-3 text-xs">
                <div>
                  <span className="text-muted">Назва пакета:</span>
                  <p className="mt-0.5 font-medium text-text">{selectedDriverInfo.title}</p>
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <span className="text-muted">Класифікація:</span>
                    <p className="mt-0.5 font-medium text-text">{selectedDriverInfo.classification || "Драйвер"}</p>
                  </div>
                  <div>
                    <span className="text-muted">Версія:</span>
                    <p className="mt-0.5 font-medium text-text">{selectedDriverInfo.version || "Не вказано"}</p>
                  </div>
                  <div>
                    <span className="text-muted">Дата випуску:</span>
                    <p className="mt-0.5 font-medium text-text">{selectedDriverInfo.last_updated || "Не вказано"}</p>
                  </div>
                  <div>
                    <span className="text-muted">Розмір архіву:</span>
                    <p className="mt-0.5 font-medium text-text">{selectedDriverInfo.size_str || "N/A"}</p>
                  </div>
                </div>

                <div>
                  <span className="text-muted">Джерело:</span>
                  <p className="mt-0.5 font-medium text-text">{selectedDriverInfo.source}</p>
                </div>

                <div>
                  <span className="text-muted">Підтримувані операційні системи:</span>
                  <div className="mt-1 rounded-lg border border-border/40 bg-bg/50 p-2 text-text/90">
                    {selectedDriverInfo.products || (isWindows ? "Windows 10 / Windows 11" : "Linux")}
                  </div>
                </div>

                <div>
                  <span className="text-muted">
                    Прямі посилання завантаження{isWindows ? " (.cab / .msu)" : ""}:
                  </span>
                  <div className="mt-1 max-h-24 overflow-y-auto rounded-lg border border-border/40 bg-bg/50 p-2 font-mono text-[11px] text-purple/90 break-all">
                    {selectedDriverInfo.download_urls.join("\n")}
                  </div>
                </div>

                <div className="rounded-xl bg-purple/10 border border-purple/20 p-3 text-purple-300">
                  <p className="font-medium">Встановлення:</p>
                  {isWindows ? (
                    <p className="mt-1 text-[11px] text-purple-200/80">
                      Розпакуйте .cab файл або відкрийте Диспетчер пристроїв Windows → Оновити драйвер → Знайти драйвери на цьому комп'ютері → виберіть теку з файлом.
                    </p>
                  ) : (
                    <p className="mt-1 text-[11px] text-purple-200/80">
                      Натисніть «Встановити» на картці драйвера: Lumen повторно перевірить
                      актуальну версію, завантажить пакет і встановить його від імені
                      адміністратора (pkexec, або термінал, якщо агента polkit немає). Після
                      встановлення перезавантажте систему. Вручну:{" "}
                      <code className="font-mono text-purple-200">
                        {selectedDriverInfo.install_command}
                      </code>
                      .
                    </p>
                  )}
                </div>
              </div>

              <div className="mt-5 flex justify-end">
                <button
                  onClick={() => setSelectedDriverInfo(null)}
                  className="rounded-xl bg-purple px-4 py-2 text-xs font-semibold text-bg hover:opacity-90"
                >
                  Зрозуміло
                </button>
              </div>
            </motion.div>
          </div>
        )}
      </AnimatePresence>
    </div>
  );
}
