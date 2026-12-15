import { motion, AnimatePresence } from "framer-motion";
import { AlertTriangle, ChevronRight, Layers, ShieldCheck, ShieldAlert, CheckCircle2, Copy, FolderOpen, Search } from "lucide-react";
import { useState, useEffect } from "react";
import type { FileGroup, SourceOption } from "../lib/types";
import { cn, ratingStars, trustLabel, trustStyles } from "../lib/utils";
import { CategoryIcon } from "./CategoryIcon";
import { type Language } from "../lib/i18n";

interface Props {
  group: FileGroup;
  index: number;
  onOpen: () => void;
  featured?: boolean;
  lang: Language;
}

// AV status icons
function AvStatusIcon({ status }: { status: string }) {
  switch (status) {
    case "clean":
      return <CheckCircle2 className="h-3 w-3 text-green" aria-label="AV: Clean" />;
    case "threat":
      return <ShieldAlert className="h-3 w-3 text-red" aria-label="AV: Threat detected" />;
    case "scanning":
      return <span className="h-3 w-3 animate-spin">⏳</span>;
    default:
      return null;
  }
}

export function FileTile({ group, index, onOpen, featured = false, lang }: Props) {
  const [imageError, setImageError] = useState(false);
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null);
  const best = group.sources[0];
  const thumbnail = group.sources.find((source) => source.thumbnail)?.thumbnail;
  const showThumb = thumbnail && !imageError;
  const sourceWord = group.sources.length === 1 ? "source" : "sources";

  // Check if any source has AV status
  const avStatus = group.sources.find((s: SourceOption) => s.av_status)?.av_status;

  const handleContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    setContextMenu({ x: e.clientX, y: e.clientY });
  };

  const handleCopyUrl = async () => {
    try {
      await navigator.clipboard.writeText(best.url);
    } catch (e) {
      console.error("Failed to copy URL:", e);
    }
    setContextMenu(null);
  };

  const handleOpenFolder = async () => {
    // TODO: Find downloaded file path for this source
    setContextMenu(null);
  };

  const handleAvScan = async () => {
    // TODO: Scan downloaded file for this source
    setContextMenu(null);
  };

  // Close context menu on click outside
  useEffect(() => {
    const handleClick = () => setContextMenu(null);
    document.addEventListener("click", handleClick);
    return () => document.removeEventListener("click", handleClick);
  }, []);

  return (
    <>
      <motion.button
        type="button"
        onClick={onOpen}
        onContextMenu={handleContextMenu}
        initial={{ opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        exit={{ opacity: 0, y: -6 }}
        transition={{ delay: Math.min(index * 0.03, 0.4), duration: 0.28, ease: "easeOut" }}
        layout
        className={cn(
          "group flex w-full items-center gap-3 rounded-xl border border-white/[0.06] bg-surface/55 p-3 text-left backdrop-blur-sm transition-all duration-200 hover:border-white/[0.12] hover:bg-surface-2/60",
          featured && "border-white/[0.09] bg-surface-2/50 p-3.5 md:col-span-2",
        )}
      >
      <div
        className={cn(
          "relative flex shrink-0 items-center justify-center overflow-hidden rounded-lg border border-white/[0.06] bg-surface-3/70",
          featured ? "h-12 w-12" : "h-10 w-10",
        )}
      >
        {showThumb ? (
          <img
            src={thumbnail}
            alt=""
            referrerPolicy="no-referrer"
            onError={() => setImageError(true)}
            className="h-full w-full object-cover"
          />
        ) : (
          <CategoryIcon
            category={group.category}
            className={cn("text-muted", featured ? "h-5 w-5" : "h-4 w-4")}
          />
        )}
      </div>

      <div className="min-w-0 flex-1">
        <h3
          className={cn(
            "truncate font-medium text-text",
            featured ? "text-base" : "text-sm",
          )}
          title={group.title}
        >
          {group.title}
        </h3>
        <div className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-[11px] text-muted">
          <span
            className={cn(
              "rounded border px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide",
              trustStyles[best.trust] ?? "border-white/10 bg-white/5 text-muted",
            )}
          >
            {trustLabel(best.trust, lang)}
          </span>
          <span className="tracking-tight text-yellow/90">{ratingStars(best.rating)}</span>
          <span>
            {group.sources.length} {sourceWord}
          </span>
          {group.has_official ? (
            <ShieldCheck className="h-3 w-3 text-green" aria-label="Official source available" />
          ) : (
            <AlertTriangle className="h-3 w-3 text-yellow" aria-label="No official source" />
          )}
          {avStatus && <AvStatusIcon status={avStatus} />}
        </div>
      </div>

      <div className="flex shrink-0 items-center gap-1.5 text-[11px] text-muted transition-colors group-hover:text-text">
        <Layers className="h-3.5 w-3.5" />
        <ChevronRight className="h-4 w-4 transition-transform group-hover:translate-x-0.5" />
      </div>
    </motion.button>

    {/* Context Menu */}
    <AnimatePresence>
      {contextMenu && (
        <motion.div
          initial={{ opacity: 0, scale: 0.95 }}
          animate={{ opacity: 1, scale: 1 }}
          exit={{ opacity: 0, scale: 0.95 }}
          className="fixed z-50 rounded-xl border border-white/10 bg-surface-2/95 shadow-2xl shadow-black/50 backdrop-blur-xl py-1"
          style={{ left: contextMenu.x, top: contextMenu.y }}
        >
          <button
            onClick={handleCopyUrl}
            className="flex w-full items-center gap-2 px-3 py-2 text-sm text-text hover:bg-white/5"
          >
            <Copy className="h-4 w-4" />
            Copy URL
          </button>
          <button
            onClick={handleOpenFolder}
            className="flex w-full items-center gap-2 px-3 py-2 text-sm text-text hover:bg-white/5"
          >
            <FolderOpen className="h-4 w-4" />
            Open folder
          </button>
          <button
            onClick={handleAvScan}
            className="flex w-full items-center gap-2 px-3 py-2 text-sm text-text hover:bg-white/5"
          >
            <Search className="h-4 w-4" />
            Scan with AV
          </button>
        </motion.div>
      )}
    </AnimatePresence>
    </>
  );
}
