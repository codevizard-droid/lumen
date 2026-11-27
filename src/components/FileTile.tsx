import { motion } from "framer-motion";
import { AlertTriangle, ChevronRight, Layers, ShieldCheck } from "lucide-react";
import { useState } from "react";
import type { FileGroup } from "../lib/types";
import { cn, ratingStars, trustLabels, trustStyles } from "../lib/utils";
import { CategoryIcon } from "./CategoryIcon";

interface Props {
  group: FileGroup;
  index: number;
  onOpen: () => void;
  featured?: boolean;
}

export function FileTile({ group, index, onOpen, featured = false }: Props) {
  const [imageError, setImageError] = useState(false);
  const best = group.sources[0];
  const thumbnail = group.sources.find((source) => source.thumbnail)?.thumbnail;
  const showThumb = thumbnail && !imageError;
  const sourceWord = group.sources.length === 1 ? "source" : "sources";

  return (
    <motion.button
      type="button"
      onClick={onOpen}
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
            {trustLabels[best.trust] ?? best.trust}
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
        </div>
      </div>

      <div className="flex shrink-0 items-center gap-1.5 text-[11px] text-muted transition-colors group-hover:text-text">
        <Layers className="h-3.5 w-3.5" />
        <ChevronRight className="h-4 w-4 transition-transform group-hover:translate-x-0.5" />
      </div>
    </motion.button>
  );
}
