import { AnimatePresence, motion } from "framer-motion";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  Loader2,
  Magnet,
  ShieldAlert,
  ShieldCheck,
  X,
} from "lucide-react";
import type { FileGroup, SourceOption } from "../lib/types";
import {
  cn,
  formatBytes,
  ratingStars,
  riskLabels,
  riskStyles,
  sourceLabels,
  trustLabels,
  trustStyles,
} from "../lib/utils";
import { CategoryIcon } from "./CategoryIcon";

// AV status icons
function AvStatusIcon({ status, threatName }: { status: string; threatName?: string | null }) {
  const showTooltip = threatName && status === "threat";
  return (
    <span
      className="flex items-center gap-1"
      title={showTooltip ? `Threat: ${threatName}` : status === "clean" ? "AV: Clean" : status === "unavailable" ? "AV: Unavailable" : "AV: Error"}
    >
      {status === "clean" && <CheckCircle2 className="h-3 w-3 text-green" />}
      {status === "threat" && <ShieldAlert className="h-3 w-3 text-red" />}
      {status === "scanning" && <span className="h-3 w-3 animate-spin">⏳</span>}
      {status === "unavailable" && <span className="h-3 w-3 text-muted">?</span>}
      {status === "error" && <AlertTriangle className="h-3 w-3 text-yellow" />}
    </span>
  );
}

interface Props {
  group: FileGroup | null;
  onClose: () => void;
  onSelect: (source: SourceOption) => void;
  resolvingId: string | null;
}

function groupHint(group: FileGroup): string | null {
  if (group.kind === "extensions") {
    return group.parent ? `Add-on for ${group.parent}` : "Add-on";
  }
  if (group.kind === "fork") {
    return group.parent ? `Fork of ${group.parent}` : "Fork";
  }
  if (group.kind === "similar") {
    return "Similar product";
  }
  return null;
}

// A short label that tells apart several downloads of the same product:
// "64-bit MSI" for a vendor endpoint, or the asset file name for GitHub.
function sourceDetail(source: SourceOption): string | null {
  const detail = source.description?.trim();
  if (!detail) {
    return null;
  }
  if (source.source === "Official") {
    return detail;
  }
  return /\.[a-z0-9]{2,6}$/i.test(detail) ? detail : null;
}

export function SourceDialog({ group, onClose, onSelect, resolvingId }: Props) {
  const sources = group?.sources ?? [];
  const hint = group ? groupHint(group) : null;

  return (
    <AnimatePresence>
      {group && (
        <div className="fixed inset-0 z-[65] flex items-center justify-center p-4">
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={onClose}
            className="absolute inset-0 bg-black/65 backdrop-blur-sm"
          />

          <motion.div
            initial={{ opacity: 0, scale: 0.96, y: 14 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.97, y: 8 }}
            transition={{ type: "spring", stiffness: 320, damping: 28 }}
            className="relative flex max-h-[85vh] w-full max-w-xl flex-col overflow-hidden rounded-2xl border border-white/10 bg-surface-2 shadow-2xl shadow-black/60"
          >
            <div className="flex items-start gap-3 border-b border-white/[0.06] px-5 py-4">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-white/[0.06] bg-surface-3/70">
                <CategoryIcon category={group.category} className="h-5 w-5 text-purple" />
              </div>
              <div className="min-w-0 flex-1">
                <h3 className="truncate text-base font-semibold text-text" title={group.title}>
                  {group.title}
                </h3>
                <p className="mt-0.5 text-xs text-muted">
                  {hint ? `${hint} · ` : ""}
                  {sources.length} {sources.length === 1 ? "source" : "sources"} · ranked by trust
                </p>
              </div>
              <button
                onClick={onClose}
                className="rounded-lg p-1.5 text-muted transition-colors hover:bg-white/5 hover:text-text"
                aria-label="Close"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="thin-scroll overflow-y-auto px-5 py-4">
              {!group.has_official && (
                <div className="mb-3 flex items-center gap-2 rounded-lg border border-yellow/20 bg-yellow/5 px-3 py-2 text-xs text-yellow">
                  <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                  No official source found. These are the available mirrors.
                </div>
              )}

              <div className="space-y-2">
                {sources.map((source) => {
                  const isTorrent = source.source === "Torrent";
                  const resolving = resolvingId === source.id;
                  const detail = sourceDetail(source);
                  return (
                    <div
                      key={source.id}
                      className="flex items-center gap-3 rounded-xl border border-white/[0.06] bg-surface/60 p-2.5"
                    >
                      <div
                        className={cn(
                          "flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border",
                          trustStyles[source.trust] ?? "border-white/10 bg-white/5 text-muted",
                        )}
                      >
                        {source.trust === "official" ? (
                          <ShieldCheck className="h-4 w-4" />
                        ) : source.trust === "verified" ? (
                          <CheckCircle2 className="h-4 w-4" />
                        ) : (
                          <ShieldAlert className="h-4 w-4" />
                        )}
                      </div>

                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                          <span className="truncate text-sm font-medium text-text">
                            {sourceLabels[source.source] ?? source.source}
                          </span>
                          <span
                            className={cn(
                              "rounded border px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide",
                              trustStyles[source.trust] ??
                                "border-white/10 bg-white/5 text-muted",
                            )}
                          >
                            {trustLabels[source.trust] ?? source.trust}
                          </span>
                          <span className="text-[11px] tracking-tight text-yellow/90">
                            {ratingStars(source.rating)}
                          </span>
                          {source.risk !== "safe" && (
                            <span
                              className={cn(
                                "rounded border px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide",
                                riskStyles[source.risk] ?? riskStyles.caution,
                              )}
                            >
                              {riskLabels[source.risk] ?? source.risk}
                            </span>
                          )}
                        </div>
                        <div className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-muted">
                          {detail && (
                            <span className="max-w-full truncate" title={detail}>
                              {detail}
                            </span>
                          )}
                          {source.size != null && (
                            <span className="shrink-0">{formatBytes(source.size)}</span>
                          )}
                          {source.seeders != null && (
                            <span className="shrink-0">{source.seeders} seeders</span>
                          )}
                          {source.av_status && (
                            <AvStatusIcon status={source.av_status} threatName={source.av_threat_name} />
                          )}
                        </div>
                      </div>

                      <button
                        onClick={() => onSelect(source)}
                        disabled={resolving}
                        className={cn(
                          "flex shrink-0 items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-all",
                          isTorrent
                            ? "bg-yellow/10 text-yellow hover:bg-yellow/20"
                            : "bg-gradient-to-r from-purple/90 to-blue/90 text-bg shadow-md shadow-purple/10 hover:brightness-110",
                          resolving && "opacity-60",
                        )}
                      >
                        {resolving ? (
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        ) : isTorrent ? (
                          <Magnet className="h-3.5 w-3.5" />
                        ) : (
                          <Download className="h-3.5 w-3.5" />
                        )}
                        {resolving ? "Resolving" : isTorrent ? "Copy magnet" : "Download"}
                      </button>
                    </div>
                  );
                })}
              </div>

              <p className="mt-4 text-center text-[11px] text-muted/70">
                Lumen завантажує файл безпосередньо. Браузер не потрібен.
              </p>
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
