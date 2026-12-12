import { AnimatePresence, motion } from "framer-motion";
import { AlertTriangle, ChevronDown, FileText, ShieldAlert, WifiOff } from "lucide-react";
import { useState } from "react";
import type { ResolvedArtifact } from "../lib/types";

interface Props {
  result: ResolvedArtifact | null;
  onCancel: () => void;
  onConfirm: (artifact: ResolvedArtifact) => void;
}

export function RiskDialog({ result, onCancel, onConfirm }: Props) {
  const [expanded, setExpanded] = useState(false);

  const riskColors = {
    safe: { border: "border-green/30", bg: "bg-green/10", text: "text-green", icon: ShieldAlert, iconBg: "bg-green/10", iconColor: "text-green" },
    caution: { border: "border-yellow/30", bg: "bg-yellow/10", text: "text-yellow", icon: AlertTriangle, iconBg: "bg-yellow/10", iconColor: "text-yellow" },
    danger: { border: "border-red/30", bg: "bg-red/10", text: "text-red", icon: AlertTriangle, iconBg: "bg-red/10", iconColor: "text-red" },
  };

  const riskMessages = {
    safe: {
      title: "File appears safe",
      summary: "This file comes from an attributed source and is not an executable. The risk of malware is very low.",
      details: [
        "Attributed source (official vendor, verified repository, or known publisher)",
        "Non-executable file type (document, archive, media)",
        "No indicators of malicious behavior detected",
      ],
    },
    caution: {
      title: "Proceed with caution",
      summary: "This file has some risk factors. Review the details before deciding to download.",
      details: [
        "Either from an unattributed source OR is an executable file",
        "Unattributed sources cannot be verified for authenticity",
        "Executable files (.exe, .msi, .appimage, .deb, .apk, etc.) can run code on your system",
        "Always verify the publisher and consider scanning with antivirus after download",
      ],
    },
    danger: {
      title: "Potentially unsafe file",
      summary: "This file comes from an unattributed source AND is an executable. High risk of malware or unwanted software.",
      details: [
        "Unattributed source (unknown website, generic file host, torrent peer)",
        "Executable file type (.exe, .msi, .appimage, .deb, .apk, etc.)",
        "Can run arbitrary code on your system with your permissions",
        "No verifiable publisher identity or code signature",
        "Strongly recommended: scan with antivirus before opening",
        "Only proceed if you explicitly trust the source",
      ],
    },
  };

  if (!result) return null;

  const colors = riskColors[result.risk as keyof typeof riskColors] || riskColors.caution;
  const messages = riskMessages[result.risk as keyof typeof riskMessages] || riskMessages.caution;
  const IconComponent = colors.icon;

  return (
    <AnimatePresence>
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
          <div className={`flex h-11 w-11 items-center justify-center rounded-2xl ${colors.border} ${colors.iconBg}`}>
            <IconComponent className={`h-5 w-5 ${colors.iconColor}`} />
          </div>
          <h3 className="mt-4 text-lg font-semibold text-text">
            {messages.title}
          </h3>
          <p className="mt-1 line-clamp-2 text-sm text-muted">{result.filename}</p>
          <p className="mt-3 text-sm leading-relaxed text-muted">
            {messages.summary}
          </p>

          {/* Expandable explanation */}
          <div className="mt-4">
            <button
              onClick={() => setExpanded(!expanded)}
              className="flex w-full items-center justify-between rounded-xl border border-white/10 bg-surface/50 px-3 py-2 text-sm text-text transition-colors hover:bg-white/5"
            >
              <span className="flex items-center gap-2">
                <FileText className="h-4 w-4 text-muted" />
                Why is this flagged?
              </span>
              <ChevronDown
                className={`h-4 w-4 text-muted transition-transform ${expanded ? "rotate-180" : ""}`}
              />
            </button>
            <AnimatePresence>
              {expanded && (
                <motion.div
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: "auto" }}
                  exit={{ opacity: 0, height: 0 }}
                  transition={{ duration: 0.2 }}
                  className="mt-3 space-y-2"
                >
                  {messages.details.map((detail, idx) => (
                    <div key={idx} className="flex items-start gap-2 text-xs text-muted">
                      <span className="mt-0.5 flex h-1.5 w-1.5 shrink-0 rounded-full bg-muted" />
                      <span>{detail}</span>
                    </div>
                  ))}
                  <div className="pt-2 border-t border-white/10 flex items-start gap-2 text-xs text-muted">
                    <WifiOff className="mt-0.5 flex h-3.5 w-3.5 shrink-0 text-red" />
                    <span>
                      <strong>Recommendation:</strong> Only continue if you trust the publisher.
                      Consider scanning with antivirus after download.
                    </span>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </div>

          <div className="mt-6 flex justify-end gap-2">
            <button
              onClick={onCancel}
              className="rounded-xl border border-white/10 px-4 py-2 text-sm text-muted transition-colors hover:bg-white/5 hover:text-text"
            >
              Cancel
            </button>
            <button
              onClick={() => onConfirm(result)}
              className={`rounded-xl px-4 py-2 text-sm font-medium text-bg transition-all ${
                result.risk === "danger" 
                  ? "bg-red/90 hover:brightness-110" 
                  : "bg-yellow/90 hover:brightness-110"
              }`}
            >
              {result.risk === "danger" ? "Download anyway" : "Continue download"}
            </button>
          </div>
        </motion.div>
      </div>
    </AnimatePresence>
  );
}
