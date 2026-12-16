import { AnimatePresence, motion } from "framer-motion";
import { ArrowUpCircle, Download, Loader2, X } from "lucide-react";
import { t, type Language } from "../lib/i18n";
import type { LumenUpdateInfo } from "../lib/types";

interface Props {
  info: LumenUpdateInfo | null;
  lang: Language;
  installing: boolean;
  error: string | null;
  progress: { downloaded: number; total: number | null } | null;
  onInstall: () => void;
  onClose: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function UpdateDialog({
  info,
  lang,
  installing,
  error,
  progress,
  onInstall,
  onClose,
}: Props) {
  if (!info) return null;

  const total = progress?.total ?? null;
  const downloaded = progress?.downloaded ?? 0;
  const percent = total && total > 0 ? Math.min(100, Math.round((downloaded / total) * 100)) : null;
  const installPhase = progress !== null && ((total !== null && downloaded >= total) || total === 0);

  return (
    <AnimatePresence>
      <div className="fixed inset-0 z-[80] flex items-center justify-center p-4">
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onClick={() => !installing && onClose()}
          className="absolute inset-0 bg-black/65 backdrop-blur-sm"
        />
        <motion.div
          initial={{ opacity: 0, scale: 0.95, y: 16 }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          exit={{ opacity: 0, scale: 0.96, y: 8 }}
          transition={{ type: "spring", stiffness: 320, damping: 28 }}
          className="relative flex max-h-[90vh] w-full max-w-md flex-col overflow-hidden rounded-2xl border border-white/10 bg-surface-2 shadow-2xl shadow-black/60"
        >
          <div className="flex items-center justify-between border-b border-white/[0.06] px-5 py-4">
            <div className="flex items-center gap-2">
              <div className="flex h-8 w-8 items-center justify-center rounded-xl border border-white/[0.06] bg-surface/50">
                <ArrowUpCircle className="h-5 w-5 text-green" />
              </div>
              <h3 className="text-base font-semibold text-text">{t("update.title", lang)}</h3>
            </div>
            <button
              onClick={onClose}
              disabled={installing}
              className="rounded-lg p-1.5 text-muted transition-colors hover:bg-white/5 hover:text-text disabled:cursor-not-allowed disabled:opacity-40"
              aria-label={t("app.close", lang)}
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          <div className="thin-scroll flex-1 space-y-4 overflow-y-auto p-5">
            <p className="text-sm text-text">
              {t("update.available", lang, {
                version: info.version,
                current: info.currentVersion,
              })}
            </p>

            {info.notes && (
              <div className="space-y-1.5">
                <h4 className="text-xs font-medium uppercase tracking-[0.14em] text-muted">
                  {t("update.notes", lang)}
                </h4>
                <div className="whitespace-pre-wrap rounded-xl border border-white/[0.06] bg-surface/50 p-3 text-xs leading-relaxed text-muted">
                  {info.notes}
                </div>
              </div>
            )}

            {installing && (
              <div className="space-y-2 rounded-xl border border-white/[0.06] bg-surface/50 p-3">
                <div className="flex items-center justify-between text-xs text-muted">
                  <span>
                    {installPhase
                      ? t("update.installing", lang)
                      : t("update.downloading", lang)}
                  </span>
                  {percent !== null && !installPhase && <span>{percent}%</span>}
                </div>
                <div className="h-1.5 overflow-hidden rounded-full bg-white/10">
                  <motion.div
                    animate={{ width: percent !== null ? `${percent}%` : "35%" }}
                    transition={{ duration: 0.25 }}
                    className="h-full rounded-full bg-gradient-to-r from-purple to-blue"
                  />
                </div>
                {total !== null && (
                  <p className="text-[11px] text-muted">
                    {formatBytes(downloaded)} / {formatBytes(total)}
                  </p>
                )}
              </div>
            )}

            {error && (
              <div className="rounded-xl border border-red/30 bg-red/10 p-3 text-xs text-red">
                <p className="font-medium">{t("update.error", lang)}</p>
                <p className="mt-1 break-words text-red/80">{error}</p>
              </div>
            )}
          </div>

          <div className="flex items-center justify-end gap-2 border-t border-white/[0.06] px-5 py-4">
            <button
              onClick={onClose}
              disabled={installing}
              className="rounded-xl border border-white/10 px-4 py-2 text-sm font-medium text-muted transition-colors hover:bg-white/5 hover:text-text disabled:cursor-not-allowed disabled:opacity-40"
            >
              {t("update.later", lang)}
            </button>
            <button
              onClick={onInstall}
              disabled={installing}
              className="flex items-center gap-1.5 rounded-xl bg-gradient-to-r from-purple/90 to-blue/90 px-4 py-2 text-sm font-medium text-bg shadow-md shadow-purple/10 hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
            >
              {installing ? (
                <>
                  <Loader2 className="h-4 w-4 animate-spin" />
                  {t("update.installing", lang)}
                </>
              ) : (
                <>
                  <Download className="h-4 w-4" />
                  {t("update.install", lang)}
                </>
              )}
            </button>
          </div>
        </motion.div>
      </div>
    </AnimatePresence>
  );
}
