import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { AnimatePresence, motion } from "framer-motion";
import { AlertCircle, Download, Search, Settings } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { CategoryPills } from "./components/CategoryPills";
import { DownloadDrawer } from "./components/DownloadDrawer";
import { DriverSearchPanel } from "./components/DriverSearchPanel";
import { FileTile } from "./components/FileTile";
import { FilterBar } from "./components/FilterBar";
import { Logo } from "./components/Logo";
import { RiskDialog } from "./components/RiskDialog";
import { SearchBar } from "./components/SearchBar";
import { SettingsDialog } from "./components/SettingsDialog";
import { SourceDialog } from "./components/SourceDialog";
import { TorrentDetailsDialog } from "./components/TorrentDetailsDialog";
import type { DownloadTask, FileGroup, GroupKind, SourceOption, ResolvedArtifact, ProviderStatus, TorrentTask, TorrentDetails } from "./lib/types";
import { copyToClipboard, cn } from "./lib/utils";

const VISIBLE_TILES = 6;

function filenameFromUrl(url: string, fallback: string): string {
  try {
    const u = new URL(url);
    const name = decodeURIComponent(u.pathname.split("/").filter(Boolean).pop() || "");
    return name || fallback;
  } catch {
    return fallback;
  }
}

export default function App() {
  const [query, setQuery] = useState("");
  const [groups, setGroups] = useState<FileGroup[]>([]);
  const [loading, setLoading] = useState(false);
  const [searched, setSearched] = useState(false);
  const [category, setCategory] = useState("all");
  const [error, setError] = useState<string | null>(null);
  const [downloads, setDownloads] = useState<DownloadTask[]>([]);
  const [torrents, setTorrents] = useState<TorrentTask[]>([]);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [downloadDir, setDownloadDir] = useState("");
  const [selectedGroup, setSelectedGroup] = useState<FileGroup | null>(null);
  const [resolvingId, setResolvingId] = useState<string | null>(null);
  const [pendingRisk, setPendingRisk] = useState<ResolvedArtifact | null>(null);
  const [torrentDetails, setTorrentDetails] = useState<TorrentDetails | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [filters, setFilters] = useState<{
    minSize: number | null;
    maxSize: number | null;
    dateFrom: string | null;
    dateTo: string | null;
    fileTypes: string[];
  }>({
    minSize: null,
    maxSize: null,
    dateFrom: null,
    dateTo: null,
    fileTypes: [],
  });
  const toastTimer = useRef<number | null>(null);

  const notify = (message: string) => {
    setToast(message);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2800);
  };

  useEffect(() => {
    invoke<DownloadTask[]>("get_downloads").then(setDownloads).catch(() => {});
    invoke<TorrentTask[]>("get_torrents").then(setTorrents).catch(() => {});
    invoke<string>("default_download_dir").then(setDownloadDir).catch(() => {});

    const unlisten = listen<DownloadTask>("download-progress", (event) => {
      setDownloads((prev) => {
        const idx = prev.findIndex((t) => t.id === event.payload.id);
        if (idx === -1) return [event.payload, ...prev];
        const copy = [...prev];
        copy[idx] = event.payload;
        return copy;
      });
      if (event.payload.status === "completed") {
        setToast(`Finished: ${event.payload.title}`);
      } else if (event.payload.status === "failed") {
        setToast(`Failed: ${event.payload.title}`);
      }
    });

    // Listen for torrent progress
    const unlistenTorrents = listen<TorrentTask>("torrent-progress", (event) => {
      setTorrents((prev) => {
        const idx = prev.findIndex((t) => t.id === event.payload.id);
        if (idx === -1) return [event.payload, ...prev];
        const copy = [...prev];
        copy[idx] = event.payload;
        return copy;
      });
      if (event.payload.status === "completed") {
        setToast(`Torrent finished: ${event.payload.name}`);
      } else if (event.payload.status === "failed") {
        setToast(`Torrent failed: ${event.payload.name}`);
      }
    });

    const shortcut = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "j") {
        e.preventDefault();
        setDrawerOpen((v) => !v);
      }
      if (e.key === "Escape") {
        setDrawerOpen(false);
        setSelectedGroup(null);
        setPendingRisk(null);
        setTorrentDetails(null);
        setSettingsOpen(false);
      }
    };
    window.addEventListener("keydown", shortcut);

    return () => {
      unlisten.then((fn) => fn());
      unlistenTorrents.then((fn) => fn());
      window.removeEventListener("keydown", shortcut);
      if (toastTimer.current) window.clearTimeout(toastTimer.current);
    };
  }, []);

  const [providerStatuses, setProviderStatuses] = useState<ProviderStatus[]>([]);

  const handleSearch = async () => {
    const q = query.trim();
    if (!q) return;
    setLoading(true);
    setError(null);
    setSearched(true);
    setSelectedGroup(null);
    try {
      const [data, statuses] = await invoke<[FileGroup[], ProviderStatus[]]>("search_with_status", { query: q, category: null });
      setGroups(data);
      setProviderStatuses(statuses);
    } catch (e) {
      setError(String(e));
      setGroups([]);
      setProviderStatuses([]);
    } finally {
      setLoading(false);
    }
  };

  const performAction = async (artifact: ResolvedArtifact) => {
    if (artifact.url.startsWith("magnet:")) {
      const ok = await copyToClipboard(artifact.url);
      notify(ok ? "Magnet link copied to clipboard" : "Could not copy magnet link");
      return;
    }

    setResolvingId(artifact.url);
    try {
      const title = filenameFromUrl(artifact.url, artifact.filename);
      const task = await invoke<DownloadTask>("start_download", {
        url: artifact.url,
        title,
        saveDir: downloadDir || null,
      });
      setDownloads((prev) => [task, ...prev.filter((t) => t.id !== task.id)]);
      setSelectedGroup(null);
      setDrawerOpen(true);
      notify(`Downloading ${title}`);
    } catch (e) {
      notify(String(e));
    } finally {
      setResolvingId(null);
    }
  };

  const handleDriverDownload = async (item: { title: string; url: string; source: string }) => {
    try {
      const task = await invoke<DownloadTask>("start_download", {
        url: item.url,
        title: item.title,
        saveDir: downloadDir || null,
      });
      setDownloads((prev) => [task, ...prev.filter((t) => t.id !== task.id)]);
      setDrawerOpen(true);
      notify(`Downloading ${item.title}`);
    } catch (e) {
      notify(String(e));
    }
  };

  const handleSourceAction = async (source: SourceOption) => {
    setResolvingId(source.id);
    try {
      // Handle magnet links
      if (source.url.startsWith("magnet:")) {
        const taskId = await invoke<string>("torrent_start", {
          magnetUrl: source.url,
          saveDir: downloadDir || null,
        });
        const all = await invoke<TorrentTask[]>("get_torrents");
        setTorrents(all);
        const details = await invoke<TorrentDetails>("torrent_details", { taskId });
        setDrawerOpen(true);
        notify(`Torrent added: ${details.name}`);
        return;
      }

      const artifact = await invoke<ResolvedArtifact>("resolve_download", {
        url: source.url,
        source: source.source,
      });
      if (artifact.risk === "danger") {
        setPendingRisk(artifact);
        return;
      }
      performAction(artifact);
    } catch (e) {
      notify(String(e));
    } finally {
      setResolvingId(null);
    }
  };

  const handlePause = async (id: string) => {
    try {
      await invoke("pause_download", { id });
    } catch (e) {
      notify(String(e));
    }
  };

  const handleResume = async (id: string) => {
    try {
      await invoke("resume_download", { id });
    } catch (e) {
      notify(String(e));
    }
  };

  const handleCancel = async (id: string) => {
    try {
      await invoke("cancel_download", { id });
    } catch (e) {
      notify(String(e));
    }
  };

  const handleReveal = async (path: string) => {
    try {
      await revealItemInDir(path);
    } catch {
      notify("Could not open the file location");
    }
  };

  // Torrent handlers
  const handleTorrentPause = async (taskId: string) => {
    try {
      await invoke("torrent_pause", { taskId });
    } catch (e) {
      notify(String(e));
    }
  };

  const handleTorrentResume = async (taskId: string) => {
    try {
      await invoke("torrent_resume", { taskId });
    } catch (e) {
      notify(String(e));
    }
  };

  const handleTorrentCancel = async (taskId: string) => {
    try {
      await invoke("torrent_cancel", { taskId, deleteFiles: false });
      setTorrents((prev) => prev.filter((t) => t.id !== taskId));
    } catch (e) {
      notify(String(e));
    }
  };

  const handleTorrentSetPriority = async (taskId: string, fileIndex: number, priority: number) => {
    try {
      await invoke("torrent_set_priority", { taskId, fileIndex, priority });
    } catch (e) {
      notify(String(e));
    }
  };

  const handleTorrentDetails = async (taskId: string) => {
    try {
      const details = await invoke<TorrentDetails>("torrent_details", { taskId });
      setTorrentDetails(details);
    } catch (e) {
      notify(String(e));
    }
  };

  const categoryGroups = useMemo(() => {
    return groups.filter((group) => {
      if (category === "all") return true;
      if (category === "media") {
        return ["video", "audio", "image"].includes(group.category);
      }
      return group.category === category;
    });
  }, [groups, category]);

  const sections = useMemo(() => {
    const visible = categoryGroups.slice(0, VISIBLE_TILES);
    const order: GroupKind[] = ["product", "similar", "extensions", "fork"];
    const labels: Record<GroupKind, string> = {
      product: "Best match",
      similar: "Similar products",
      extensions: "Extensions & add-ons",
      fork: "Forks",
    };
    return order
      .map((kind) => ({
        kind,
        label: labels[kind],
        groups: visible.filter((group) => group.kind === kind),
      }))
      .filter((section) => section.groups.length > 0);
  }, [categoryGroups]);

  // Filter groups based on active filters
  const filteredSections = useMemo(() => {
    if (!filters.minSize && !filters.maxSize && !filters.dateFrom && !filters.dateTo && filters.fileTypes.length === 0) {
      return sections;
    }
    
    return sections.map((section) => ({
      ...section,
      groups: section.groups.filter((group) => {
        const best = group.sources[0];
        const size = best.size || 0;
        
        // Size filter
        if (filters.minSize !== null && size < filters.minSize) return false;
        if (filters.maxSize !== null && size > filters.maxSize) return false;
        
        // Date filter - we'd need created_at or similar field in sources
        // For now, skip date filtering as SourceOption doesn't have dates
        
        // File type filter
        if (filters.fileTypes.length > 0) {
          const category = group.category.toLowerCase();
          const hasMatchingType = filters.fileTypes.some((ft) => {
            if (ft === category) return true;
            // Map file types to categories
            const typeMap: Record<string, string[]> = {
              video: ["video"],
              audio: ["audio"],
              image: ["image"],
              document: ["document"],
              archive: ["archive"],
              executable: ["executable"],
              torrent: ["torrent"],
            };
            return typeMap[ft]?.includes(category) ?? false;
          });
          if (!hasMatchingType) return false;
        }
        
        return true;
      }),
    })).filter((section) => section.groups.length > 0);
  }, [sections, filters]);

  const visibleFilteredCount = filteredSections.reduce((total, section) => total + section.groups.length, 0);

  const activeDownloads = downloads.filter(
    (t) => t.status === "downloading" || t.status === "paused",
  ).length;

  return (
    <div className="grain relative flex h-screen w-screen flex-col overflow-hidden bg-bg text-text">
      <div className="pointer-events-none absolute inset-0 overflow-hidden">
        <div className="absolute -left-40 -top-40 h-[480px] w-[480px] rounded-full bg-purple/[0.07] blur-[120px]" />
        <div className="absolute -right-40 top-1/3 h-[420px] w-[420px] rounded-full bg-blue/[0.06] blur-[120px]" />
        <div className="absolute -bottom-40 left-1/3 h-[420px] w-[420px] rounded-full bg-green/[0.05] blur-[120px]" />
      </div>

      <header className="relative z-10 shrink-0 px-6 pt-6 sm:px-10">
        <div className="mx-auto flex w-full max-w-5xl items-center justify-between">
          <Logo />
          <div className="flex items-center gap-2">
            <button
              onClick={() => setSettingsOpen(true)}
              className="rounded-xl border border-white/[0.06] bg-surface/60 p-2 text-muted backdrop-blur-md transition-colors hover:border-white/10 hover:text-text"
              aria-label="Settings"
            >
              <Settings className="h-4 w-4" />
            </button>
            <button
              onClick={() => setDrawerOpen(true)}
              className="relative flex items-center gap-2 rounded-xl border border-white/[0.06] bg-surface/60 px-3.5 py-2 text-sm text-muted backdrop-blur-md transition-colors hover:border-white/10 hover:text-text"
            >
              <Download className="h-4 w-4" />
              <span className="hidden sm:inline">Downloads</span>
              {activeDownloads > 0 && (
                <span className="flex h-5 min-w-5 items-center justify-center rounded-full bg-purple px-1 text-[10px] font-bold text-bg">
                  {activeDownloads}
                </span>
              )}
            </button>
          </div>
        </div>

        {category !== "driver" && (
          <>
            <SearchBar
              value={query}
              onChange={setQuery}
              onSearch={handleSearch}
              onSelectHistory={setQuery}
              loading={loading}
            />
            <CategoryPills active={category} onChange={setCategory} />
          </>
        )}

        {/* Provider Status Bar */}
        {searched && providerStatuses.length > 0 && category !== "driver" && (
          <div className="mx-auto mt-3 w-full max-w-5xl">
            <div className="flex flex-wrap items-center gap-2 text-[11px]">
              <span className="text-muted/60">Sources:</span>
              {providerStatuses.map((status, idx) => (
                <span
                  key={idx}
                  className={cn(
                    "rounded-full border px-2 py-0.5 text-[10px] font-medium uppercase tracking-wide",
                    status.status === "ok" && "border-green/30 bg-green/10 text-green",
                    status.status === "timeout" && "border-yellow/30 bg-yellow/10 text-yellow",
                    status.status === "error" && "border-red/30 bg-red/10 text-red"
                  )}
                  title={status.error || `${status.result_count} results`}
                >
                  {status.name}
                  {status.status !== "ok" && (
                    <>
                      <span className="ml-1">·</span>
                      {status.status === "timeout" ? "Timeout" : "Error"}
                    </>
                  )}
                  {status.status === "ok" && status.result_count > 0 && (
                    <span className="ml-1 text-[9px] opacity-70">{status.result_count}</span>
                  )}
                </span>
              ))}
            </div>
          </div>
        )}
      </header>

      <main className="relative z-10 flex-1 overflow-y-auto px-6 pb-24 pt-6 sm:px-10">
        <div className="mx-auto w-full max-w-5xl">
          {category === "driver" ? (
            <DriverSearchPanel
              onDownload={handleDriverDownload}
              onClose={() => setCategory("all")}
            />
          ) : (
            <>
              {error && (
            <div className="mb-4 flex items-start gap-3 rounded-2xl border border-red/20 bg-red/5 p-4 text-sm text-red">
              <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
              <div>
                <p className="font-medium">Search failed</p>
                <p className="mt-1 text-xs text-red/80">{error}</p>
              </div>
            </div>
          )}

          {loading && (
            <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2">
              {Array.from({ length: 6 }).map((_, i) => (
                <div
                  key={i}
                  className="flex h-[66px] items-center gap-3 rounded-xl border border-white/[0.04] bg-surface/40 p-3"
                >
                  <div className="shimmer h-10 w-10 shrink-0 rounded-lg" />
                  <div className="flex-1 space-y-2">
                    <div className="shimmer h-3.5 w-1/2 rounded" />
                    <div className="shimmer h-2.5 w-3/4 rounded" />
                  </div>
                </div>
              ))}
            </div>
          )}

          {!loading && !searched && (
            <motion.div
              initial={{ opacity: 0, y: 16 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.15 }}
              className="flex flex-col items-center justify-center py-24 text-center"
            >
              <div className="relative mb-6 flex h-20 w-20 items-center justify-center rounded-3xl border border-white/[0.06] bg-gradient-to-br from-purple/10 via-blue/5 to-green/10">
                <Search className="h-8 w-8 text-purple/70" />
                <div className="absolute inset-0 -z-10 rounded-3xl bg-purple/10 blur-2xl" />
              </div>
              <h2 className="text-xl font-semibold text-text">Знайдіть файл, а не веб-сайт</h2>
              <p className="mt-2 max-w-md text-sm leading-relaxed text-muted">
                Пошук програми, документа чи медіа-файлу. Lumen знаходить найкращі джерела
                і завантажує файл прямо в додаток.
              </p>
              <div className="mt-6 flex flex-wrap items-center justify-center gap-2 text-[11px] text-muted">
                {["Official", "Verified", "Community"].map((level) => (
                  <span
                    key={level}
                    className="rounded-full border border-white/[0.06] bg-surface/50 px-3 py-1"
                  >
                    {level}
                  </span>
                ))}
              </div>
            </motion.div>
          )}

          {!loading && searched && visibleFilteredCount === 0 && !error && (
            <div className="flex flex-col items-center justify-center py-20 text-center">
              <div className="mb-4 flex h-16 w-16 items-center justify-center rounded-2xl border border-white/[0.06] bg-surface-2">
                <Search className="h-7 w-7 text-muted" />
              </div>
              <p className="text-sm font-medium text-text">No files found</p>
              <p className="mt-1 max-w-sm text-xs text-muted">
                Try a different file name, or switch to the All category.
              </p>
            </div>
          )}

          {!loading && visibleFilteredCount > 0 && (
            <>
              <FilterBar
                filters={filters}
                onChange={setFilters}
                onClear={() => setFilters({
                  minSize: null,
                  maxSize: null,
                  dateFrom: null,
                  dateTo: null,
                  fileTypes: [],
                })}
                hasActiveFilters={filters.minSize !== null || filters.maxSize !== null || filters.dateFrom !== null || filters.dateTo !== null || filters.fileTypes.length > 0}
              />
              <div className="mb-3 flex items-center justify-between">
                <h2 className="text-[11px] font-medium uppercase tracking-[0.18em] text-muted">
                  Results
                </h2>
                <span className="text-[11px] text-muted">
                  Showing {visibleFilteredCount} of {categoryGroups.length}
                </span>
              </div>
              {filteredSections.map((section) => (
                <section key={section.kind} className="mb-5 last:mb-0">
                  <h3 className="mb-2 text-[10px] font-medium uppercase tracking-[0.16em] text-muted/70">
                    {section.label}
                  </h3>
                  <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2">
                    <AnimatePresence mode="popLayout">
                      {section.groups.map((group, index) => (
                        <FileTile
                          key={group.id}
                          group={group}
                          index={index}
                          featured={section.kind === "product"}
                          onOpen={() => setSelectedGroup(group)}
                        />
                      ))}
                    </AnimatePresence>
                  </div>
                </section>
              ))}
            </>
          )}
            </>
          )}
        </div>
      </main>

      <DownloadDrawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        tasks={downloads}
        torrents={torrents}
        onPause={handlePause}
        onResume={handleResume}
        onCancel={handleCancel}
        onReveal={handleReveal}
        onTorrentPause={handleTorrentPause}
        onTorrentResume={handleTorrentResume}
        onTorrentCancel={handleTorrentCancel}
        onTorrentDetails={handleTorrentDetails}
        downloadDir={downloadDir}
      />

      <SourceDialog
        group={selectedGroup}
        onClose={() => setSelectedGroup(null)}
        onSelect={handleSourceAction}
        resolvingId={resolvingId}
      />

      <RiskDialog
        result={pendingRisk}
        onCancel={() => setPendingRisk(null)}
        onConfirm={(source) => {
          setPendingRisk(null);
          performAction(source);
        }}
      />

      <TorrentDetailsDialog
        details={torrentDetails}
        onClose={() => setTorrentDetails(null)}
        onPause={handleTorrentPause}
        onResume={handleTorrentResume}
        onCancel={handleTorrentCancel}
        onSetPriority={handleTorrentSetPriority}
      />

      <SettingsDialog
        isOpen={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        currentDownloadDir={downloadDir}
        onDownloadDirChange={setDownloadDir}
      />

      <AnimatePresence>
        {toast && (
          <motion.div
            initial={{ opacity: 0, y: 20, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 10, scale: 0.96 }}
            className="fixed bottom-6 left-1/2 z-[60] -translate-x-1/2 rounded-xl border border-white/10 bg-surface-2/95 px-4 py-2.5 text-sm text-text shadow-2xl shadow-black/50 backdrop-blur-xl"
          >
            {toast}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
