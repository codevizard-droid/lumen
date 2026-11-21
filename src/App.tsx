import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { AnimatePresence, motion } from "framer-motion";
import { AlertCircle, Download, Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { CategoryPills } from "./components/CategoryPills";
import { DownloadDrawer } from "./components/DownloadDrawer";
import { Logo } from "./components/Logo";
import { ResultCard } from "./components/ResultCard";
import { RiskDialog } from "./components/RiskDialog";
import { SearchBar } from "./components/SearchBar";
import type { DownloadTask, SearchResult } from "./lib/types";
import { copyToClipboard } from "./lib/utils";

function isDirectFile(url: string): boolean {
  try {
    const path = new URL(url).pathname.toLowerCase();
    const exts = [
      ".zip",
      ".tar.gz",
      ".tgz",
      ".7z",
      ".rar",
      ".exe",
      ".msi",
      ".appimage",
      ".deb",
      ".rpm",
      ".dmg",
      ".pkg",
      ".mp4",
      ".mkv",
      ".mp3",
      ".flac",
      ".pdf",
      ".epub",
      ".iso",
      ".apk",
      ".jar",
      ".bin",
    ];
    return exts.some((ext) => path.endsWith(ext));
  } catch {
    return false;
  }
}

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
  const [results, setResults] = useState<SearchResult[]>([]);
  const [loading, setLoading] = useState(false);
  const [searched, setSearched] = useState(false);
  const [category, setCategory] = useState("all");
  const [error, setError] = useState<string | null>(null);
  const [downloads, setDownloads] = useState<DownloadTask[]>([]);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [downloadDir, setDownloadDir] = useState("");
  const [resolvingId, setResolvingId] = useState<string | null>(null);
  const [pendingRisk, setPendingRisk] = useState<SearchResult | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const toastTimer = useRef<number | null>(null);

  const notify = (message: string) => {
    setToast(message);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2800);
  };

  useEffect(() => {
    invoke<DownloadTask[]>("get_downloads").then(setDownloads).catch(() => {});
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

    const shortcut = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "j") {
        e.preventDefault();
        setDrawerOpen((v) => !v);
      }
      if (e.key === "Escape") {
        setDrawerOpen(false);
      }
    };
    window.addEventListener("keydown", shortcut);

    return () => {
      unlisten.then((fn) => fn());
      window.removeEventListener("keydown", shortcut);
      if (toastTimer.current) window.clearTimeout(toastTimer.current);
    };
  }, []);

  const handleSearch = async () => {
    const q = query.trim();
    if (!q) return;
    setLoading(true);
    setError(null);
    setSearched(true);
    try {
      const data = await invoke<SearchResult[]>("search", { query: q, category: null });
      setResults(data);
    } catch (e) {
      setError(String(e));
      setResults([]);
    } finally {
      setLoading(false);
    }
  };

  const performAction = async (result: SearchResult) => {
    if (result.source === "Torrent") {
      const ok = await copyToClipboard(result.url);
      notify(ok ? "Magnet link copied to clipboard" : "Could not copy magnet link");
      return;
    }

    if (result.source === "Web" && !isDirectFile(result.url)) {
      try {
        await openUrl(result.url);
      } catch {
        notify("Could not open link");
      }
      return;
    }

    setResolvingId(result.id);
    try {
      const resolved = await invoke<string>("resolve_download", {
        url: result.url,
        source: result.source,
      });

      if (result.source === "Web" && !isDirectFile(resolved)) {
        await openUrl(resolved);
        return;
      }

      const title = filenameFromUrl(resolved, result.title);
      const task = await invoke<DownloadTask>("start_download", {
        url: resolved,
        title,
        saveDir: downloadDir || null,
      });
      setDownloads((prev) => [task, ...prev.filter((t) => t.id !== task.id)]);
      setDrawerOpen(true);
      notify(`Downloading ${title}`);
    } catch (e) {
      notify(String(e));
    } finally {
      setResolvingId(null);
    }
  };

  const handleAction = (result: SearchResult) => {
    if (result.risk === "danger") {
      setPendingRisk(result);
      return;
    }
    performAction(result);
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

  const filtered = useMemo(() => {
    return results.filter((r) => {
      if (category === "all") return true;
      if (category === "media") return ["video", "audio", "image"].includes(r.category);
      if (category === "torrent") return r.source === "Torrent";
      if (category === "web") return r.source === "Web";
      return r.category === category;
    });
  }, [results, category]);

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

        <SearchBar
          value={query}
          onChange={setQuery}
          onSearch={handleSearch}
          loading={loading}
        />
        <CategoryPills active={category} onChange={setCategory} />
      </header>

      <main className="relative z-10 flex-1 overflow-y-auto px-6 pb-24 pt-6 sm:px-10">
        <div className="mx-auto w-full max-w-5xl">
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
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              {Array.from({ length: 6 }).map((_, i) => (
                <div
                  key={i}
                  className="h-[132px] rounded-2xl border border-white/[0.04] bg-surface/40 p-4"
                >
                  <div className="flex gap-4">
                    <div className="shimmer h-12 w-12 shrink-0 rounded-xl" />
                    <div className="flex-1 space-y-2">
                      <div className="shimmer h-3 w-24 rounded" />
                      <div className="shimmer h-4 w-3/4 rounded" />
                      <div className="shimmer h-3 w-full rounded" />
                    </div>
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
              <h2 className="text-xl font-semibold text-text">Search the universe</h2>
              <p className="mt-2 max-w-md text-sm leading-relaxed text-muted">
                Find apps, documents, media, and torrents from multiple sources at once.
                Everything downloads right here.
              </p>
              <div className="mt-6 flex flex-wrap items-center justify-center gap-2 text-[11px] text-muted">
                {["GitHub", "Archive.org", "Torrents", "Web"].map((s) => (
                  <span
                    key={s}
                    className="rounded-full border border-white/[0.06] bg-surface/50 px-3 py-1"
                  >
                    {s}
                  </span>
                ))}
              </div>
            </motion.div>
          )}

          {!loading && searched && filtered.length === 0 && !error && (
            <div className="flex flex-col items-center justify-center py-20 text-center">
              <div className="mb-4 flex h-16 w-16 items-center justify-center rounded-2xl border border-white/[0.06] bg-surface-2">
                <Search className="h-7 w-7 text-muted" />
              </div>
              <p className="text-sm font-medium text-text">No results found</p>
              <p className="mt-1 max-w-sm text-xs text-muted">
                Try a different keyword, or switch to the All category to see everything.
              </p>
            </div>
          )}

          {!loading && filtered.length > 0 && (
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              <AnimatePresence mode="popLayout">
                {filtered.map((result, index) => (
                  <ResultCard
                    key={result.id}
                    result={result}
                    index={index}
                    onAction={handleAction}
                    resolving={resolvingId === result.id}
                  />
                ))}
              </AnimatePresence>
            </div>
          )}
        </div>
      </main>

      <DownloadDrawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        tasks={downloads}
        onPause={handlePause}
        onResume={handleResume}
        onCancel={handleCancel}
        onReveal={handleReveal}
        downloadDir={downloadDir}
      />

      <RiskDialog
        result={pendingRisk}
        onCancel={() => setPendingRisk(null)}
        onConfirm={(result) => {
          setPendingRisk(null);
          performAction(result);
        }}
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
