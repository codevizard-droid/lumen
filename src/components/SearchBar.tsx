import { Command, Loader2, Search } from "lucide-react";
import { motion } from "framer-motion";
import { useEffect, useRef } from "react";

interface Props {
  value: string;
  onChange: (value: string) => void;
  onSearch: () => void;
  loading: boolean;
}

export function SearchBar({ value, onChange, onSearch, loading }: Props) {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        inputRef.current?.focus();
      }
      if (e.key === "Escape") {
        inputRef.current?.blur();
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);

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
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") onSearch();
          }}
          autoFocus
          placeholder="Search apps, documents, media, torrents..."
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
    </motion.div>
  );
}
