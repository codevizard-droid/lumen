import { Filter, X, ChevronDown, Calendar, HardDrive } from "lucide-react";
import { motion, AnimatePresence } from "framer-motion";
import { useState } from "react";
import { cn } from "../lib/utils";

export interface SearchFilters {
  minSize: number | null;
  maxSize: number | null;
  dateFrom: string | null;
  dateTo: string | null;
  fileTypes: string[];
}

interface FilterBarProps {
  filters: SearchFilters;
  onChange: (filters: SearchFilters) => void;
  onClear: () => void;
  hasActiveFilters: boolean;
}

const FILE_TYPES = [
  { value: "video", label: "Video", extensions: ["mp4", "mkv", "avi", "mov", "webm"] },
  { value: "audio", label: "Audio", extensions: ["mp3", "flac", "wav", "ogg", "m4a"] },
  { value: "image", label: "Image", extensions: ["jpg", "png", "gif", "webp", "svg"] },
  { value: "document", label: "Documents", extensions: ["pdf", "doc", "docx", "txt", "md"] },
  { value: "archive", label: "Archives", extensions: ["zip", "rar", "7z", "tar", "gz"] },
  { value: "executable", label: "Executables", extensions: ["exe", "msi", "appimage", "deb", "rpm", "dmg"] },
  { value: "torrent", label: "Torrents", extensions: ["torrent", "magnet"] },
  { value: "other", label: "Other", extensions: [] },
];

export function FilterBar({ filters, onChange, onClear, hasActiveFilters }: FilterBarProps) {
  const [expanded, setExpanded] = useState(hasActiveFilters);
  const [sizeUnit, setSizeUnit] = useState<"MB" | "GB">("MB");

  const formatSize = (bytes: number | null) => {
    if (bytes === null) return "";
    if (sizeUnit === "MB") return `${Math.round(bytes / (1024 * 1024))} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  };

  const parseSize = (str: string) => {
    const num = parseFloat(str);
    if (isNaN(num)) return null;
    return sizeUnit === "MB" ? num * 1024 * 1024 : num * 1024 * 1024 * 1024;
  };

  const handleMinSizeChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = parseSize(e.target.value);
    onChange({ ...filters, minSize: value });
  };

  const handleMaxSizeChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = parseSize(e.target.value);
    onChange({ ...filters, maxSize: value });
  };

  const handleDateFromChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    onChange({ ...filters, dateFrom: e.target.value || null });
  };

  const handleDateToChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    onChange({ ...filters, dateTo: e.target.value || null });
  };

  const handleFileTypeChange = (type: string) => {
    const newTypes = filters.fileTypes.includes(type)
      ? filters.fileTypes.filter((t) => t !== type)
      : [...filters.fileTypes, type];
    onChange({ ...filters, fileTypes: newTypes });
  };

  const activeFilterCount = 
    (filters.minSize !== null ? 1 : 0) +
    (filters.maxSize !== null ? 1 : 0) +
    (filters.dateFrom !== null ? 1 : 0) +
    (filters.dateTo !== null ? 1 : 0) +
    filters.fileTypes.length;

  return (
    <div className="mb-3">
      <button
        onClick={() => setExpanded(!expanded)}
        className={cn(
          "flex items-center gap-2 rounded-xl border px-3 py-2 text-sm font-medium transition-colors",
          hasActiveFilters
            ? "border-purple/40 bg-purple/10 text-purple"
            : "border-white/[0.06] bg-surface/50 text-text hover:bg-white/5"
        )}
      >
        <Filter className="h-4 w-4" />
        <span>Filters</span>
        {hasActiveFilters && (
          <span className="flex h-5 min-w-5 items-center justify-center rounded-full bg-purple px-1.5 text-[10px] font-bold text-bg">
            {activeFilterCount}
          </span>
        )}
        <ChevronDown className={cn("h-4 w-4 transition-transform", expanded && "rotate-180")} />
      </button>

      <AnimatePresence>
        {expanded && (
          <motion.div
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: "auto" }}
            exit={{ opacity: 0, height: 0 }}
            className="mt-2 rounded-xl border border-white/10 bg-surface/50 p-4 space-y-4"
          >
            {/* Size Range */}
            <div className="space-y-3">
              <label className="flex items-center gap-2 text-sm font-medium text-text">
                <HardDrive className="h-4 w-4 text-muted" />
                Size range
              </label>
              <div className="flex items-center gap-2">
                <div className="flex-1">
                  <input
                    type="text"
                    placeholder="Min"
                    value={filters.minSize !== null ? formatSize(filters.minSize) : ""}
                    onChange={handleMinSizeChange}
                    className="w-full rounded-xl border border-white/10 bg-surface/50 px-3 py-2 text-sm text-text placeholder:text-muted/60"
                  />
                  <p className="mt-1 text-[10px] text-muted">Minimum file size</p>
                </div>
                <div className="flex-1">
                  <input
                    type="text"
                    placeholder="Max"
                    value={filters.maxSize !== null ? formatSize(filters.maxSize) : ""}
                    onChange={handleMaxSizeChange}
                    className="w-full rounded-xl border border-white/10 bg-surface/50 px-3 py-2 text-sm text-text placeholder:text-muted/60"
                  />
                  <p className="mt-1 text-[10px] text-muted">Maximum file size</p>
                </div>
              </div>
              <select
                value={sizeUnit}
                onChange={(e) => setSizeUnit(e.target.value as "MB" | "GB")}
                className="w-auto rounded-lg border border-white/10 bg-surface/50 px-2 py-1 text-sm text-text"
              >
                <option value="MB">MB</option>
                <option value="GB">GB</option>
              </select>
            </div>

            {/* Date Range */}
            <div className="space-y-3">
              <label className="flex items-center gap-2 text-sm font-medium text-text">
                <Calendar className="h-4 w-4 text-muted" />
                Date modified
              </label>
              <div className="flex items-center gap-2 flex-wrap">
                <div className="flex-1 min-w-[150px]">
                  <input
                    type="date"
                    value={filters.dateFrom || ""}
                    onChange={handleDateFromChange}
                    className="w-full rounded-xl border border-white/10 bg-surface/50 px-3 py-2 text-sm text-text"
                  />
                  <p className="mt-1 text-[10px] text-muted">From</p>
                </div>
                <div className="flex-1 min-w-[150px]">
                  <input
                    type="date"
                    value={filters.dateTo || ""}
                    onChange={handleDateToChange}
                    className="w-full rounded-xl border border-white/10 bg-surface/50 px-3 py-2 text-sm text-text"
                  />
                  <p className="mt-1 text-[10px] text-muted">To</p>
                </div>
              </div>
            </div>

            {/* File Types */}
            <div className="space-y-3">
              <label className="flex items-center gap-2 text-sm font-medium text-text">
                File types
              </label>
              <div className="flex flex-wrap gap-2">
                {FILE_TYPES.map((type) => (
                  <button
                    key={type.value}
                    onClick={() => handleFileTypeChange(type.value)}
                    className={cn(
                      "rounded-lg border px-3 py-1.5 text-sm font-medium transition-colors",
                      filters.fileTypes.includes(type.value)
                        ? "border-purple bg-purple/10 text-purple"
                        : "border-white/[0.06] bg-surface/50 text-text hover:bg-white/5"
                    )}
                  >
                    {type.label}
                  </button>
                ))}
              </div>
            </div>

            {/* Clear button */}
            {hasActiveFilters && (
              <button
                onClick={onClear}
                className="w-full flex items-center justify-center gap-2 rounded-xl border border-red/30 bg-red/10 px-4 py-2 text-sm font-medium text-red transition-colors hover:bg-red/20"
              >
                <X className="h-4 w-4" />
                Clear all filters
              </button>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}