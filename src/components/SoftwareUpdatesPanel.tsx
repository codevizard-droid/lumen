import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import {
  AlertTriangle,
  ArrowUpCircle,
  Check,
  CheckCircle2,
  Copy,
  PackageCheck,
  RefreshCw,
  Search,
} from "lucide-react";
import type { UpdateCheckResult } from "../lib/types";
import { copyToClipboard } from "../lib/utils";
import { t, type Language } from "../lib/i18n";

const sourceColors: Record<string, string> = {
  pacman: "bg-green/10 text-green border-green/20",
  AUR: "bg-purple/10 text-purple border-purple/20",
  APT: "bg-red/10 text-red border-red/20",
  DNF: "bg-blue/10 text-blue border-blue/20",
  Zypper: "bg-green/10 text-green border-green/20",
  Flatpak: "bg-blue/10 text-blue border-blue/20",
  Snap: "bg-yellow/10 text-yellow border-yellow/20",
  Winget: "bg-blue/10 text-blue border-blue/20",
};

interface Props {
  lang: Language;
}

export function SoftwareUpdatesPanel({ lang }: Props) {
  const [result, setResult] = useState<UpdateCheckResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [copied, setCopied] = useState<string | null>(null);
  const copiedTimer = useRef<number | null>(null);

  const check = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await invoke<UpdateCheckResult>("check_software_updates");
      setResult(data);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    check();
  }, [check]);

  useEffect(() => {
    return () => {
      if (copiedTimer.current) window.clearTimeout(copiedTimer.current);
    };
  }, []);

  const handleCopy = async (command: string) => {
    const ok = await copyToClipboard(command);
    if (!ok) return;
    setCopied(command);
    if (copiedTimer.current) window.clearTimeout(copiedTimer.current);
    copiedTimer.current = window.setTimeout(() => setCopied(null), 1800);
  };

  const needle = filter.trim().toLowerCase();
  const updates = (result?.updates ?? []).filter((u) => {
    if (!needle) return true;
    return (
      u.name.toLowerCase().includes(needle) ||
      u.id.toLowerCase().includes(needle) ||
      u.source.toLowerCase().includes(needle)
    );
  });

  return (
    <div className="relative mx-auto flex w-full max-w-4xl flex-col">
      <div className="mb-5 flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-border/50 bg-surface/50 p-5">
        <div className="flex items-start gap-3">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-purple/30 bg-purple/20 text-purple">
            <PackageCheck className="h-5 w-5" />
          </div>
          <div>
            <p className="text-sm text-text">{t("updates.subtitle", lang)}</p>
            <p className="mt-1 text-xs text-muted">{t("updates.note", lang)}</p>
          </div>
        </div>
        <button
          onClick={check}
          disabled={loading}
          className="flex items-center gap-2 rounded-xl bg-gradient-to-r from-purple to-blue px-4 py-2.5 text-xs font-semibold text-bg shadow-md transition hover:opacity-90 disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          {loading ? t("updates.checking", lang) : t("updates.check", lang)}
        </button>
      </div>

      {error && (
        <div className="mb-5 flex items-start gap-3 rounded-xl border border-red/30 bg-red/10 p-4 text-xs text-red">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
          <div>
            <p className="font-medium">{t("updates.error", lang)}</p>
            <p className="mt-1 opacity-80">{error}</p>
          </div>
        </div>
      )}

      {loading && !result && (
        <div className="flex flex-col items-center justify-center rounded-2xl border border-border/50 bg-surface/40 py-16 text-center">
          <RefreshCw className="mb-3 h-7 w-7 animate-spin text-purple" />
          <p className="text-sm text-muted">{t("updates.checking", lang)}</p>
        </div>
      )}

      {result && (
        <>
          <div className="mb-5 grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            <div className="rounded-xl border border-border/50 bg-surface/40 px-4 py-3">
              <p className="text-[11px] uppercase tracking-wider text-muted">
                {t("updates.installed", lang)}
              </p>
              <p className="mt-1 text-lg font-semibold text-text">
                {result.installed_count}
              </p>
            </div>
            <div className="rounded-xl border border-border/50 bg-surface/40 px-4 py-3">
              <p className="text-[11px] uppercase tracking-wider text-muted">
                {t("updates.available", lang)}
              </p>
              <p className="mt-1 text-lg font-semibold text-amber-400">
                {result.updates.length}
              </p>
            </div>
            <div className="rounded-xl border border-border/50 bg-surface/40 px-4 py-3">
              <p className="text-[11px] uppercase tracking-wider text-muted">
                {t("updates.sources", lang)}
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
                {t("updates.warnings", lang)}
              </div>
              <ul className="space-y-1 pl-6 opacity-90">
                {result.warnings.map((warning, index) => (
                  <li key={index} className="break-words">{warning}</li>
                ))}
              </ul>
            </div>
          )}

          {result.updates.length === 0 ? (
            <div className="flex flex-col items-center justify-center rounded-2xl border border-border/50 bg-surface/40 py-14 text-center">
              <CheckCircle2 className="mb-3 h-10 w-10 text-green opacity-80" />
              <p className="text-sm font-medium text-text">
                {t("updates.up_to_date", lang)}
              </p>
              <p className="mt-1 max-w-sm text-xs text-muted">
                {t("updates.up_to_date_desc", lang)}
              </p>
            </div>
          ) : (
            <>
              <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
                <h3 className="text-sm font-medium text-text">
                  {t("updates.found", lang, { count: result.updates.length })}
                </h3>
                <div className="relative w-full sm:w-64">
                  <input
                    type="text"
                    value={filter}
                    onChange={(e) => setFilter(e.target.value)}
                    placeholder={t("updates.filter", lang)}
                    className="w-full rounded-xl border border-border/50 bg-surface px-3 py-2 pl-9 text-xs text-text placeholder-muted/60 outline-none transition focus:border-purple/50"
                  />
                  <Search className="absolute left-3 top-2.5 h-3.5 w-3.5 text-muted" />
                </div>
              </div>

              {updates.length === 0 ? (
                <div className="rounded-2xl border border-border/50 bg-surface/40 py-10 text-center text-xs text-muted">
                  {t("updates.empty_filter", lang)}
                </div>
              ) : (
                <motion.div
                  initial={{ opacity: 0, y: 8 }}
                  animate={{ opacity: 1, y: 0 }}
                  className="space-y-2.5"
                >
                  {updates.map((update) => (
                    <div
                      key={`${update.source}-${update.id}-${update.available_version}`}
                      className="rounded-2xl border border-border/50 bg-surface/50 p-4 transition hover:border-purple/30"
                    >
                      <div className="flex items-start gap-3">
                        <ArrowUpCircle className="mt-0.5 h-5 w-5 shrink-0 text-amber-400" />
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <h4 className="truncate text-sm font-medium text-text">
                              {update.name}
                            </h4>
                            <span
                              className={`rounded-md border px-1.5 py-0.5 text-[10px] font-medium ${
                                sourceColors[update.source] ??
                                "border-border/50 bg-surface text-muted"
                              }`}
                            >
                              {update.source}
                            </span>
                          </div>
                          <p className="mt-0.5 truncate font-mono text-[11px] text-muted">
                            {update.id}
                          </p>
                          <div className="mt-2 flex flex-wrap items-center gap-2 text-xs">
                            <span className="text-muted">
                              {t("updates.current", lang)}:{" "}
                              <code className="font-mono text-text/90">
                                {update.current_version}
                              </code>
                            </span>
                            <span className="text-muted">→</span>
                            <span className="font-medium text-green">
                              {t("updates.available", lang)}:{" "}
                              <code className="font-mono">{update.available_version}</code>
                            </span>
                          </div>

                          {update.update_command && (
                            <div className="mt-2.5 flex items-center justify-between gap-2 rounded-lg border border-border/40 bg-bg/50 px-2.5 py-1.5">
                              <code className="min-w-0 flex-1 truncate font-mono text-[11px] text-purple/90">
                                {update.update_command}
                              </code>
                              <button
                                onClick={() => handleCopy(update.update_command!)}
                                title={t("updates.copy_command", lang)}
                                className="flex shrink-0 items-center gap-1 rounded-md border border-border/50 px-2 py-1 text-[10px] text-muted transition hover:border-purple/40 hover:text-purple"
                              >
                                {copied === update.update_command ? (
                                  <>
                                    <Check className="h-3 w-3" />
                                    {t("updates.copied", lang)}
                                  </>
                                ) : (
                                  <Copy className="h-3 w-3" />
                                )}
                              </button>
                            </div>
                          )}
                        </div>
                      </div>
                    </div>
                  ))}
                </motion.div>
              )}
            </>
          )}
        </>
      )}
    </div>
  );
}
