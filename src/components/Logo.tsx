import { motion } from "framer-motion";
import appLogo from "../../src-tauri/icons/icon.png";

export function Logo() {
  return (
    <div className="flex select-none items-center gap-3">
      <motion.div
        initial={{ rotate: -12, scale: 0.85 }}
        animate={{ rotate: 0, scale: 1 }}
        transition={{ type: "spring", stiffness: 220, damping: 16 }}
        className="relative flex h-10 w-10 items-center justify-center rounded-2xl border border-white/10 bg-gradient-to-br from-purple/25 via-blue/15 to-green/15 shadow-[0_0_30px_-6px_rgba(196,167,231,0.55)]"
      >
        <img
          src={appLogo}
          alt="Lumen"
          className="h-5 w-5 object-contain"
        />
        <div className="absolute inset-0 -z-10 rounded-2xl bg-purple/20 blur-xl" />
      </motion.div>
      <div className="flex flex-col leading-none">
        <span className="text-gradient text-lg font-semibold tracking-[0.22em]">LUMEN</span>
        <span className="mt-1 text-[10px] uppercase tracking-[0.28em] text-muted">
          Universal Search
        </span>
      </div>
    </div>
  );
}
