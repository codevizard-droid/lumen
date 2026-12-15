import { Command, Loader2, Search, Clock, X } from "lucide-react";
import { motion, AnimatePresence } from "framer-motion";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { SearchHistoryEntry } from "../lib/types";
import { t, type Language } from "../lib/i18n";

interface Props {
  value: string;
  onChange: (value: string) => void;
  onSearch: () => void;
  onSelectHistory: (query: string) => void;
  loading: boolean;
  lang: Language;
  placeholder?: string;
}

export function SearchBar({ value, onChange, onSearch, onSelectHistory, loading, lang, placeholder: placeholderOverride }: Props) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [showHistory, setShowHistory] = useState(false);
  const [history, setHistory] = useState<SearchHistoryEntry[]>([]);
  const [historyLoading, setHistoryLoading] = useState(false);

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        inputRef.current?.focus();
      }
      if (e.key === "Escape") {
        inputRef.current?.blur();
        setShowHistory(false);
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);

  const loadHistory = async () => {
    setHistoryLoading(true);
    try {
      const entries = await invoke<SearchHistoryEntry[]>("db_get_search_history", { limit: 10 });
      setHistory(entries);
      setShowHistory(entries.length > 0);
    } catch (e) {
      console.error("Failed to load search history:", e);
    } finally {
      setHistoryLoading(false);
    }
  };

  const handleFocus = () => {
    if (value.trim() === "" && history.length === 0) {
      loadHistory();
    } else if (value.trim() === "") {
      setShowHistory(true);
    }
  };

  const handleSelect = (query: string) => {
    onChange(query);
    onSelectHistory(query);
    setShowHistory(false);
    inputRef.current?.focus();
  };

  const handleClearHistory = async () => {
    try {
      await invoke("db_clear_search_history");
      setHistory([]);
      setShowHistory(false);
    } catch (e) {
      console.error("Failed to clear history:", e);
    }
  };

  return (
    <motion.div
      initial={{ opacity: 0, y: -12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ delay: 0.05, duration: 0.4 }}
      className="relative mx-auto mt-7 w-full max-w-3xl"
    >
      <div className="group relative flex items-center gap-3 rounded-2xl border border-white/10 bg-surface/70 px-5 py-3 shadow-2xl shadow-black/40 backdrop-blur-xl transition-all duration-300 focus-within:border-purple/40 focus-within:shadow-purple/10">
        <Search className="h-5 w-5 shrink-0 text-muted transition-colors group-focus-within:text-purple" />
        <input
          ref={inputRef}
          value={value}
          onChange={(e) => {
            onChange(e.target.value);
            if (e.target.value.trim() === "") {
              loadHistory();
            } else {
              setShowHistory(false);
            }
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") onSearch();
          }}
          onFocus={handleFocus}
          onBlur={() => setTimeout(() => setShowHistory(false), 150)}
          autoFocus
          placeholder={placeholderOverride || t("search.placeholder", lang)}
          className="flex-1 bg-transparent text-base text-text outline-none placeholder:text-muted/60"
        />
        <div className="hidden items-center gap-1 rounded-lg border border-white/10 bg-surface-2/80 px-2 py-1 text-[10px] text-muted sm:flex">
          <Command className="h-3 w-3" />
          <span>K</span>
        </div>
        <button
          onClick={onSearch}
          disabled={loading || !value.trim()}
          className="relative flex items-center gap-2 rounded-xl bg-gradient-to-r from-purple/90 to-blue/90 px-4 py-2 text-sm font-medium text-bg shadow-lg shadow-purple/20 transition-all hover:brightness-110 disabled:opacity-40 disabled:hover:brightness-100"
        >
          {loading ? (
            <Loader2 className="h-4 w-4 animate-spin" />
          ) : (
            <Search className="h-4 w-4" />
          )}
          <span className="hidden sm:inline">Search</span>
        </button>
      </div>

      {/* History Dropdown */}
      <AnimatePresence>
        {showHistory && history.length > 0 && (
          <motion.div
            initial={{ opacity: 0, y: -8, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -4, scale: 0.98 }}
            transition={{ duration: 0.15 }}
            className="absolute top-full left-0 right-0 z-20 mt-2 rounded-2xl border border-white/10 bg-surface-2/95 shadow-2xl shadow-black/50 backdrop-blur-xl overflow-hidden"
          >
            <div className="px-4 py-3 flex items-center justify-between border-b border-white/10">
              <span className="text-[11px] font-medium uppercase tracking-wide text-muted">Recent searches</span>
              <button
                onClick={handleClearHistory}
                disabled={historyLoading}
                className="flex items-center gap-1 rounded-lg px-2 py-1 text-[10px] text-muted hover:text-red hover:bg-red/10 transition-colors"
              >
                <X className="h-3 w-3" />
                Clear
              </button>
            </div>
            <div className="max-h-60 overflow-y-auto">
              {history.map((entry) => (
                <button
                  key={entry.id}
                  onClick={() => handleSelect(entry.query)}
                  className="w-full flex items-center gap-3 px-4 py-2.5 text-left transition-colors hover:bg-white/5 first:rounded-t-none last:rounded-b-none"
                >
                  <Clock className="h-4 w-4 shrink-0 text-muted" />
                  <span className="flex-1 text-sm text-text truncate">{entry.query}</span>
                  <span className="text-[10px] text-muted shrink-0">
                    {entry.result_count} results
                  </span>
                </button>
              ))}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </motion.div>
  );
}