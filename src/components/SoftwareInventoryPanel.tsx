import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import {
  AlertTriangle,
  Boxes,
  RefreshCw,
  Search,
} from "lucide-react";
import type { InventoryResult } from "../lib/types";
import { t, type Language } from "../lib/i18n";

const PAGE_SIZE = 100;

const sourceColors: Record<string, string> = {
  pacman: "bg-green/10 text-green border-green/20",
  AUR: "bg-purple/10 text-purple border-purple/20",
  DPKG: "bg-red/10 text-red border-red/20",
  RPM: "bg-blue/10 text-blue border-blue/20",
  Flatpak: "bg-blue/10 text-blue border-blue/20",
  Snap: "bg-yellow/10 text-yellow border-yellow/20",
  "Windows Registry": "bg-blue/10 text-blue border-blue/20",
};

interface Props {
  lang: Language;
}

export function SoftwareInventoryPanel({ lang }: Props) {
  const [result, setResult] = useState<InventoryResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [sourceFilter, setSourceFilter] = useState("all");
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);

  const scan = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await invoke<InventoryResult>("get_software_inventory");
      setResult(data);
      setSourceFilter("all");
      setVisibleCount(PAGE_SIZE);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    scan();
  }, [scan]);

  const sourceCounts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const app of result?.apps ?? []) {
      counts.set(app.source, (counts.get(app.source) ?? 0) + 1);
    }
    return counts;
  }, [result]);

  const sortedSources = useMemo(
    () => Array.from(sourceCounts.entries()).sort((a, b) => a[0].localeCompare(b[0])),
    [sourceCounts],
  );

  const needle = filter.trim().toLowerCase();

  const filtered = useMemo(() => {
    return (result?.apps ?? []).filter((app) => {
      if (sourceFilter !== "all" && app.source !== sourceFilter) return false;
      if (!needle) return true;
      return [app.name, app.id, app.version, app.source, app.publisher ?? "", app.install_location ?? ""]
        .some((value) => value.toLowerCase().includes(needle));
    });
  }, [result, sourceFilter, needle]);

  useEffect(() => {
    setVisibleCount(PAGE_SIZE);
  }, [sourceFilter, needle]);

  const visible = filtered.slice(0, visibleCount);
  const remaining = filtered.length - visible.length;

  return (
    <div className="relative mx-auto flex w-full max-w-4xl flex-col">
      <div className="mb-5 flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-border/50 bg-surface/50 p-5">
        <div className="flex items-start gap-3">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-purple/30 bg-purple/20 text-purple">
            <Boxes className="h-5 w-5" />
          </div>
          <div>
            <p className="text-sm text-text">{t("inventory.subtitle", lang)}</p>
            <p className="mt-1 text-xs text-muted">{t("inventory.note", lang)}</p>
          </div>
        </div>
        <button
          onClick={scan}
          disabled={loading}
          className="flex items-center gap-2 rounded-xl bg-gradient-to-r from-purple to-blue px-4 py-2.5 text-xs font-semibold text-bg shadow-md transition hover:opacity-90 disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          {loading ? t("inventory.loading", lang) : t("inventory.refresh", lang)}
        </button>
      </div>

      {error && (
        <div className="mb-5 flex items-start gap-3 rounded-xl border border-red/30 bg-red/10 p-4 text-xs text-red">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
          <div>
            <p className="font-medium">{t("inventory.error", lang)}</p>
            <p className="mt-1 opacity-80">{error}</p>
          </div>
        </div>
      )}

      {loading && !result && (
        <div className="flex flex-col items-center justify-center rounded-2xl border border-border/50 bg-surface/40 py-16 text-center">
          <RefreshCw className="mb-3 h-7 w-7 animate-spin text-purple" />
          <p className="text-sm text-muted">{t("inventory.loading", lang)}</p>
        </div>
      )}

      {result && (
        <>
          <div className="mb-5 grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            <div className="rounded-xl border border-border/50 bg-surface/40 px-4 py-3">
              <p className="text-[11px] uppercase tracking-wider text-muted">
                {t("inventory.total", lang)}
              </p>
              <p className="mt-1 text-lg font-semibold text-text">
                {result.apps.length}
              </p>
            </div>
            <div className="rounded-xl border border-border/50 bg-surface/40 px-4 py-3">
              <p className="text-[11px] uppercase tracking-wider text-muted">
                {t("inventory.sources", lang)}
              </p>
              <div className="mt-1.5 flex flex-wrap gap-1.5">
                {result.sources_checked.length === 0 ? (
                  <span className="text-xs text-muted">—</span>
                ) : (
                  result.sources_checked.map((source) => (
                    <span
                      key={source}
                      className={`rounded-md border px-1.5 py-0.5 text-[10px] font-medium ${
                        sourceColors[source] ?? "bg-surface text-muted border-border/50"
                      }`}
                    >
                      {source}
                    </span>
                  ))
                )}
              </div>
            </div>
          </div>

          {result.warnings.length > 0 && (
            <div className="mb-5 rounded-xl border border-amber-500/30 bg-amber-500/10 p-4 text-xs text-amber-300">
              <div className="mb-1.5 flex items-center gap-2 font-medium">
                <AlertTriangle className="h-4 w-4 shrink-0" />
                {t("inventory.warnings", lang)}
              </div>
              <ul className="space-y-1 pl-6 opacity-90">
                {result.warnings.map((warning, index) => (
                  <li key={index} className="break-words">{warning}</li>
                ))}
              </ul>
            </div>
          )}

          {result.apps.length === 0 ? (
            <div className="flex flex-col items-center justify-center rounded-2xl border border-border/50 bg-surface/40 py-14 text-center">
              <Boxes className="mb-3 h-10 w-10 text-muted opacity-80" />
              <p className="text-sm font-medium text-text">
                {t("inventory.empty", lang)}
              </p>
              <p className="mt-1 max-w-sm text-xs text-muted">
                {t("inventory.empty_desc", lang)}
              </p>
            </div>
          ) : (
            <>
              <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
                <h3 className="text-sm font-medium text-text">
                  {result.apps.length} {t("inventory.total", lang)}
                </h3>
                <div className="relative w-full sm:w-72">
                  <input
                    type="text"
                    value={filter}
                    onChange={(e) => setFilter(e.target.value)}
                    placeholder={t("inventory.filter", lang)}
                    className="w-full rounded-xl border border-border/50 bg-surface px-3 py-2 pl-9 text-xs text-text placeholder-muted/60 outline-none transition focus:border-purple/50"
                  />
                  <Search className="absolute left-3 top-2.5 h-3.5 w-3.5 text-muted" />
                </div>
              </div>

              <div className="mb-4 flex flex-wrap gap-1.5">
                <button
                  onClick={() => setSourceFilter("all")}
                  className={`rounded-lg border px-2.5 py-1 text-[11px] font-medium transition ${
                    sourceFilter === "all"
                      ? "border-purple/50 bg-purple/20 text-purple"
                      : "border-border/50 bg-surface/50 text-muted hover:border-purple/30 hover:text-text"
                  }`}
                >
                  {t("cat.all", lang)} ({result.apps.length})
                </button>
                {sortedSources.map(([source, count]) => (
                  <button
                    key={source}
                    onClick={() => setSourceFilter(source)}
                    className={`rounded-lg border px-2.5 py-1 text-[11px] font-medium transition ${
                      sourceFilter === source
                        ? "border-purple/50 bg-purple/20 text-purple"
                        : `${sourceColors[source] ?? "border-border/50 bg-surface/50 text-muted"} hover:border-purple/30`
                    }`}
                  >
                    {source} ({count})
                  </button>
                ))}
              </div>

              {filtered.length === 0 ? (
                <div className="rounded-2xl border border-border/50 bg-surface/40 py-10 text-center text-xs text-muted">
                  {t("inventory.empty_filter", lang)}
                </div>
              ) : (
                <>
                  <div className="mb-2 text-[11px] text-muted">
                    {t("inventory.count", lang, {
                      shown: visible.length,
                      total: filtered.length,
                    })}
                  </div>
                  <motion.div
                    initial={{ opacity: 0, y: 8 }}
                    animate={{ opacity: 1, y: 0 }}
                    className="space-y-2"
                  >
                    {visible.map((app) => (
                      <div
                        key={`${app.source}-${app.id}`}
                        className="flex items-start gap-3 rounded-xl border border-border/50 bg-surface/50 p-3.5 transition hover:border-purple/30"
                      >
                        <Boxes className="mt-0.5 h-4 w-4 shrink-0 text-purple/80" />
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <h4 className="truncate text-sm font-medium text-text">
                              {app.name}
                            </h4>
                            <span
                              className={`rounded-md border px-1.5 py-0.5 text-[10px] font-medium ${
                                sourceColors[app.source] ??
                                "border-border/50 bg-surface text-muted"
                              }`}
                            >
                              {app.source}
                            </span>
                          </div>
                          <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-muted">
                            {app.version && (
                              <span>
                                {t("inventory.version", lang)}:{" "}
                                <code className="font-mono text-text/80">
                                  {app.version}
                                </code>
                              </span>
                            )}
                            {app.id && app.id !== app.name && (
                              <span className="truncate font-mono">{app.id}</span>
                            )}
                            {app.publisher && (
                              <span>
                                {t("inventory.publisher", lang)}: {app.publisher}
                              </span>
                            )}
                            {app.install_location && (
                              <span className="truncate">
                                {t("inventory.location", lang)}:{" "}
                                <span className="font-mono">{app.install_location}</span>
                              </span>
                            )}
                          </div>
                        </div>
                      </div>
                    ))}
                  </motion.div>

                  {remaining > 0 && (
                    <div className="mt-4 flex justify-center">
                      <button
                        onClick={() => setVisibleCount((value) => value + PAGE_SIZE)}
                        className="rounded-xl border border-border/60 bg-surface px-4 py-2 text-xs text-muted transition hover:border-purple/40 hover:text-text"
                      >
                        {t("inventory.show_more", lang, { count: remaining })}
                      </button>
                    </div>
                  )}
                </>
              )}
            </>
          )}
        </>
      )}
    </div>
  );
}
