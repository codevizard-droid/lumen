import { motion } from "framer-motion";

// The mark is the same four-point star as the app icon
// (Installers/linux/lumen.svg) drawn inline so it stays crisp at any size and
// picks up the header's glow without shipping a second copy of the artwork.
function StarMark({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 512 512"
      className={className}
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        <linearGradient id="lumen-mark-gradient" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#c4a7e7" />
          <stop offset="50%" stopColor="#8fb8f6" />
          <stop offset="100%" stopColor="#a8d8a0" />
        </linearGradient>
      </defs>
      <path
        d="M256 96 L286 226 L416 256 L286 286 L256 416 L226 286 L96 256 L226 226 Z"
        fill="url(#lumen-mark-gradient)"
      />
    </svg>
  );
}

export function Logo() {
  return (
    <div className="flex select-none items-center gap-3">
      <motion.div
        initial={{ rotate: -12, scale: 0.85 }}
        animate={{ rotate: 0, scale: 1 }}
        transition={{ type: "spring", stiffness: 220, damping: 16 }}
        className="relative flex h-10 w-10 items-center justify-center rounded-2xl border border-white/10 bg-gradient-to-br from-purple/25 via-blue/15 to-green/15 shadow-[0_0_30px_-6px_rgba(196,167,231,0.55)]"
      >
        <StarMark className="h-7 w-7 drop-shadow-[0_0_10px_rgba(196,167,231,0.65)]" />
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
