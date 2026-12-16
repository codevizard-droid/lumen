import { motion } from "framer-motion";
import { AppWindow, ArrowUpCircle, Boxes, Cpu, FileText, Film, Package, Sparkles } from "lucide-react";
import { cn } from "../lib/utils";
import { t, type Language } from "../lib/i18n";

const categories = [
  { id: "all", key: "cat.all", icon: Sparkles },
  { id: "app", key: "cat.apps", icon: AppWindow },
  { id: "document", key: "cat.documents", icon: FileText },
  { id: "media", key: "cat.media", icon: Film },
  { id: "other", key: "cat.archives", icon: Package },
  { id: "driver", key: "cat.drivers", icon: Cpu, isSpecial: true },
  { id: "updates", key: "cat.updates", icon: ArrowUpCircle, isSpecial: true },
  { id: "inventory", key: "cat.inventory", icon: Boxes, isSpecial: true },
];

interface Props {
  active: string;
  onChange: (id: string) => void;
  lang: Language;
}

export function CategoryPills({ active, onChange, lang }: Props) {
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
              cat.isSpecial && !isActive && "border border-purple/30 bg-purple/10 text-purple-300 hover:border-purple/50",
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
            <span className="relative z-10 font-medium">{t(cat.key, lang)}</span>
          </button>
        );
      })}
    </div>
  );
}
