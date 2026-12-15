import { motion } from "framer-motion";
import {
  AppWindow,
  Download,
  ExternalLink,
  FileText,
  Film,
  Globe,
  Image as ImageIcon,
  Loader2,
  Magnet,
  Music,
  Package,
  ShieldAlert,
  ShieldCheck,
  Star,
} from "lucide-react";
import { useState } from "react";
import type { SearchResult } from "../lib/types";
import { cn, formatBytes, riskLabel, riskStyles, sourceStyles, sourceLabel } from "../lib/utils";
import { type Language } from "../lib/i18n";

interface Props {
  result: SearchResult;
  index: number;
  onAction: (result: SearchResult) => void;
  resolving: boolean;
  lang: Language;
}

function CategoryIcon({ category, className }: { category: string; className?: string }) {
  switch (category) {
    case "app":
      return <AppWindow className={className} />;
    case "document":
      return <FileText className={className} />;
    case "video":
      return <Film className={className} />;
    case "audio":
      return <Music className={className} />;
    case "image":
      return <ImageIcon className={className} />;
    case "web":
      return <Globe className={className} />;
    default:
      return <Package className={className} />;
  }
}

export function ResultCard({ result, index, onAction, resolving, lang }: Props) {
  const [imageError, setImageError] = useState(false);
  const isTorrent = result.source === "Torrent";
  const isWeb = result.source === "Web";
  const showThumb = result.thumbnail && !imageError;

  return (
    <motion.div
      initial={{ opacity: 0, y: 18 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -8 }}
      transition={{ delay: Math.min(index * 0.035, 0.5), duration: 0.35, ease: "easeOut" }}
      layout
      className="group relative flex flex-col overflow-hidden rounded-2xl border border-white/[0.06] bg-surface/55 p-4 backdrop-blur-sm transition-all duration-300 hover:-translate-y-0.5 hover:border-white/[0.12] hover:bg-surface-2/60 hover:shadow-2xl hover:shadow-black/30"
    >
      <div className="flex items-start gap-4">
        <div className="relative flex h-12 w-12 shrink-0 items-center justify-center overflow-hidden rounded-xl border border-white/[0.06] bg-surface-3/70">
          {showThumb ? (
            <img
              src={result.thumbnail!}
              alt=""
              referrerPolicy="no-referrer"
              onError={() => setImageError(true)}
              className="h-full w-full object-cover"
            />
          ) : (
            <CategoryIcon category={result.category} className="h-5 w-5 text-muted" />
          )}
        </div>

        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-1.5">
            <span
              className={cn(
                "rounded-md border px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide",
                sourceStyles[result.source] ?? "border-white/10 bg-white/5 text-muted",
              )}
            >
              {sourceLabel(result.source, lang)}
            </span>
            {result.risk !== "safe" ? (
              <span
                className={cn(
                  "flex items-center gap-1 rounded-md border px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide",
                  riskStyles[result.risk] ?? riskStyles.caution,
                )}
              >
                <ShieldAlert className="h-3 w-3" />
                {riskLabel(result.risk, lang)}
              </span>
            ) : (
              <span className="flex items-center gap-1 text-[10px] text-green/80">
                <ShieldCheck className="h-3 w-3" />
                {riskLabel("safe", lang)}
              </span>
            )}
          </div>

          <h3 className="mt-2 line-clamp-1 text-sm font-medium text-text" title={result.title}>
            {result.title}
          </h3>
          {result.description && (
            <p className="mt-1 line-clamp-2 text-xs leading-relaxed text-muted">
              {result.description}
            </p>
          )}
        </div>
      </div>

      <div className="mt-4 flex items-center justify-between gap-3 border-t border-white/[0.04] pt-3">
        <div className="flex min-w-0 items-center gap-3 text-[11px] text-muted">
          {result.size != null && <span>{formatBytes(result.size)}</span>}
          {result.seeders != null && (
            <span className="flex items-center gap-1">
              <Star className="h-3 w-3 text-yellow/70" />
              {result.seeders}
            </span>
          )}
          <span className="hidden sm:inline">Match {Math.round(result.score)}%</span>
        </div>

        <button
          onClick={() => onAction(result)}
          disabled={resolving}
          className={cn(
            "flex shrink-0 items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-all",
            isTorrent
              ? "bg-yellow/10 text-yellow hover:bg-yellow/20"
              : isWeb
                ? "bg-purple/10 text-purple hover:bg-purple/20"
                : "bg-gradient-to-r from-purple/90 to-blue/90 text-bg shadow-md shadow-purple/10 hover:brightness-110",
            resolving && "opacity-60",
          )}
        >
          {resolving ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : isTorrent ? (
            <Magnet className="h-3.5 w-3.5" />
          ) : isWeb ? (
            <ExternalLink className="h-3.5 w-3.5" />
          ) : (
            <Download className="h-3.5 w-3.5" />
          )}
          {resolving ? "Resolving" : isTorrent ? "Copy magnet" : isWeb ? "Open" : "Download"}
        </button>
      </div>
    </motion.div>
  );
}
