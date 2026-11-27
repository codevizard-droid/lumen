import { AnimatePresence, motion } from "framer-motion";
import { AlertTriangle } from "lucide-react";
import type { SourceOption } from "../lib/types";
import { sourceLabels } from "../lib/utils";

interface Props {
  result: SourceOption | null;
  onCancel: () => void;
  onConfirm: (result: SourceOption) => void;
}

export function RiskDialog({ result, onCancel, onConfirm }: Props) {
  return (
    <AnimatePresence>
      {result && (
        <div className="fixed inset-0 z-[70] flex items-center justify-center p-4">
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={onCancel}
            className="absolute inset-0 bg-black/60 backdrop-blur-sm"
          />
          <motion.div
            initial={{ opacity: 0, scale: 0.95, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: 8 }}
            transition={{ type: "spring", stiffness: 320, damping: 28 }}
            className="relative w-full max-w-md rounded-2xl border border-white/10 bg-surface-2 p-6 shadow-2xl shadow-black/60"
          >
            <div className="flex h-11 w-11 items-center justify-center rounded-2xl border border-red/20 bg-red/10">
              <AlertTriangle className="h-5 w-5 text-red" />
            </div>
            <h3 className="mt-4 text-lg font-semibold text-text">
              Potentially unsafe file
            </h3>
            <p className="mt-1 line-clamp-2 text-sm text-muted">{result?.title}</p>
            <p className="mt-3 text-sm leading-relaxed text-muted">
              This file comes from{" "}
              <span className="text-text">
                {result ? (sourceLabels[result.source] ?? result.source) : "an unknown source"}
              </span>{" "}
              and may contain malware or unwanted software. Only continue if you trust the
              publisher.
            </p>
            <div className="mt-6 flex justify-end gap-2">
              <button
                onClick={onCancel}
                className="rounded-xl border border-white/10 px-4 py-2 text-sm text-muted transition-colors hover:bg-white/5 hover:text-text"
              >
                Cancel
              </button>
              <button
                onClick={() => result && onConfirm(result)}
                className="rounded-xl bg-red/90 px-4 py-2 text-sm font-medium text-bg transition-all hover:brightness-110"
              >
                Download anyway
              </button>
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
