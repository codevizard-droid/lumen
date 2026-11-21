import { motion } from "framer-motion";
import { AppWindow, FileText, Film, Globe, Magnet, Sparkles } from "lucide-react";
import { cn } from "../lib/utils";

const categories = [
  { id: "all", label: "All", icon: Sparkles },
  { id: "app", label: "Apps", icon: AppWindow },
  { id: "document", label: "Documents", icon: FileText },
  { id: "media", label: "Media", icon: Film },
  { id: "torrent", label: "Torrents", icon: Magnet },
  { id: "web", label: "Web", icon: Globe },
];

interface Props {
  active: string;
  onChange: (id: string) => void;
}

export function CategoryPills({ active, onChange }: Props) {
  return (
    <div className="mx-auto mt-5 flex w-full max-w-3xl flex-wrap items-center justify-center gap-1.5">
      {categories.map((cat) => {
        const Icon = cat.icon;
        const isActive = active === cat.id;
        return (
          <button
            key={cat.id}
            onClick={() => onChange(cat.id)}
            className={cn(
              "relative flex items-center gap-2 rounded-full px-4 py-2 text-sm transition-colors duration-200",
              isActive ? "text-bg" : "text-muted hover:text-text",
            )}
          >
            {isActive && (
              <motion.div
                layoutId="active-category-pill"
                className="absolute inset-0 rounded-full bg-gradient-to-r from-purple to-blue shadow-lg shadow-purple/20"
                transition={{ type: "spring", stiffness: 380, damping: 30 }}
              />
            )}
            <Icon className="relative z-10 h-4 w-4" />
            <span className="relative z-10 font-medium">{cat.label}</span>
          </button>
        );
      })}
    </div>
  );
}
