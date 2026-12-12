import { AnimatePresence, motion } from "framer-motion";
import {
  AlertTriangle,
  ChevronDown,
  Download,
  FileText,
  Pause,
  Play,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  X,
  Wifi,
  Users,
  HardDrive,
  Network,
  Upload,
} from "lucide-react";
import { useState } from "react";
import type { TorrentDetails, TorrentFileDetail, PeerDetail } from "../lib/types";
import {
  cn,
  formatBytes,
  formatSpeed,
} from "../lib/utils";

interface Props {
  details: TorrentDetails | null;
  onClose: () => void;
  onPause: (taskId: string) => void;
  onResume: (taskId: string) => void;
  onCancel: (taskId: string) => void;
  onSetPriority: (taskId: string, fileIndex: number, priority: number) => void;
}

const PRIORITY_LABELS = ["Do not download", "Low", "Normal", "High"];
const PRIORITY_COLORS = [
  "bg-red/20 text-red",
  "bg-yellow/20 text-yellow",
  "bg-blue/20 text-blue",
  "bg-green/20 text-green",
];

function FileRow({ file, onPriorityChange }: { file: TorrentFileDetail; onPriorityChange: (priority: number) => void }) {
  const [expanded, setExpanded] = useState(false);
  const progressPercent = Math.round(file.progress * 100);

  return (
    <div className="border-b border-white/[0.04] last:border-0">
      <button
        onClick={() => setExpanded(!expanded)}
        className="flex w-full items-center gap-3 p-3 text-left transition-colors hover:bg-white/[0.02]"
      >
        <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-white/10 bg-surface/50">
          <FileText className="h-4 w-4 text-muted" />
        </div>
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-medium text-text">{file.path.split("/").pop()}</p>
          <div className="mt-1 flex items-center gap-2 text-[11px] text-muted">
            <span>{formatBytes(file.length)}</span>
            <span className="flex items-center gap-1">
              <span className={cn("rounded px-1.5 py-0.5 text-[10px]", PRIORITY_COLORS[file.priority] || PRIORITY_COLORS[2])}>
                {PRIORITY_LABELS[file.priority] || "Normal"}
              </span>
              <select
                value={file.priority}
                onChange={(e) => onPriorityChange(Number(e.target.value))}
                className="rounded border border-white/10 bg-surface/50 px-1.5 py-0.5 text-[11px] text-text"
                onClick={(e) => e.stopPropagation()}
              >
                {PRIORITY_LABELS.map((label, i) => (
                  <option key={i} value={i}>{label}</option>
                ))}
              </select>
            </span>
          </div>
        </div>
        <div className="flex items-center gap-2 text-sm text-text">
          <span className="w-16 text-right">{progressPercent}%</span>
          <ChevronDown className={cn("h-4 w-4 text-muted transition-transform", expanded && "rotate-180")} />
        </div>
      </button>

      <AnimatePresence>
        {expanded && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            className="px-11 pb-3"
          >
            <div className="h-1.5 bg-surface/50 rounded-full overflow-hidden">
              <motion.div
                initial={{ width: 0 }}
                animate={{ width: `${progressPercent}%` }}
                className="h-full bg-gradient-to-r from-purple to-blue"
                transition={{ duration: 0.5, ease: "easeOut" }}
              />
            </div>
            <div className="mt-2 grid grid-cols-2 gap-2 text-[11px] text-muted">
              <div>
                <span className="font-medium">Path:</span> {file.path}
              </div>
              <div>
                <span className="font-medium">Priority:</span> {PRIORITY_LABELS[file.priority]}
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function PeerRow({ peer }: { peer: PeerDetail }) {
  return (
    <div className="flex items-center gap-3 p-2 rounded-lg border border-white/[0.04] bg-surface/30">
      <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-white/10 bg-surface/50">
        <Users className="h-4 w-4 text-muted" />
      </div>
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium text-text">{peer.ip}</p>
        <p className="text-[11px] text-muted">{peer.client || "Unknown client"}</p>
      </div>
      <div className="flex items-center gap-3 text-[11px] text-muted shrink-0">
        <span className="flex items-center gap-1">
          <Network className="h-3 w-3" />
          {formatSpeed(peer.download_speed)}/s ↓
        </span>
        <span className="flex items-center gap-1">
          <Network className="h-3 w-3" />
          {formatSpeed(peer.upload_speed)}/s ↑
        </span>
        <span className="text-green">{Math.round(peer.progress * 100)}%</span>
      </div>
    </div>
  );
}

export function TorrentDetailsDialog({
  details,
  onClose,
  onPause,
  onResume,
  onCancel,
  onSetPriority,
}: Props) {
  const [activeTab, setActiveTab] = useState<"files" | "peers" | "trackers">("files");

  if (!details) return null;

  const isDownloading = details.status === "downloading";
  const isPaused = details.status === "paused";
  const isCompleted = details.status === "completed" || details.status === "seeding";

  return (
    <AnimatePresence>
      <div className="fixed inset-0 z-[70] flex items-center justify-center p-4">
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onClick={onClose}
          className="absolute inset-0 bg-black/65 backdrop-blur-sm"
        />
        <motion.div
          initial={{ opacity: 0, scale: 0.95, y: 16 }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          exit={{ opacity: 0, scale: 0.96, y: 8 }}
          transition={{ type: "spring", stiffness: 320, damping: 28 }}
          className="relative flex max-h-[90vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl border border-white/10 bg-surface-2 shadow-2xl shadow-black/60"
        >
          {/* Header */}
          <div className="flex items-start gap-3 border-b border-white/[0.06] px-5 py-4">
            <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-xl border border-white/[0.06] bg-surface-3/70">
              <HardDrive className="h-6 w-6 text-purple" />
            </div>
            <div className="min-w-0 flex-1">
              <h3 className="truncate text-base font-semibold text-text" title={details.name}>
                {details.name}
              </h3>
              <p className="mt-0.5 text-xs text-muted">
                {details.info_hash.slice(0, 16)}... · {formatBytes(details.total_size)}
              </p>
            </div>
            <button
              onClick={onClose}
              className="rounded-lg p-1.5 text-muted transition-colors hover:bg-white/5 hover:text-text"
              aria-label="Close"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          {/* Status Bar */}
          <div className="flex flex-wrap items-center gap-2 border-b border-white/[0.06] px-5 py-3 bg-surface/30">
            <span
              className={cn(
                "rounded-full border px-2 py-0.5 text-[10px] font-medium uppercase tracking-wide",
                isCompleted && "border-green/30 bg-green/10 text-green",
                isDownloading && "border-blue/30 bg-blue/10 text-blue",
                isPaused && "border-yellow/30 bg-yellow/10 text-yellow",
                details.status === "failed" && "border-red/30 bg-red/10 text-red",
                details.status === "queued" && "border-muted/30 bg-muted/10 text-muted",
              )}
            >
              {details.status}
            </span>

            <div className="flex items-center gap-1.5 text-[11px] text-muted ml-auto">
              <span className="flex items-center gap-1">
                <Wifi className="h-3 w-3" />
                {details.peers_connected}/{details.peers_total}
              </span>
              <span className="flex items-center gap-1">
                <Download className="h-3 w-3" />
                {formatSpeed(details.download_speed)}/s
              </span>
              <span className="flex items-center gap-1">
                <Upload className="h-3 w-3" />
                {formatSpeed(details.upload_speed)}/s
              </span>
              {details.av_status && (
                <span className="flex items-center gap-1">
                  <ShieldCheck className="h-3 w-3" />
                  {details.av_status === "clean" && <span className="text-green">Clean</span>}
                  {details.av_status === "threat" && <span className="text-red">Threat</span>}
                  {details.av_status === "unavailable" && <span className="text-muted">Unavailable</span>}
                  {details.av_status === "scanning" && <span className="text-yellow">Scanning...</span>}
                </span>
              )}
            </div>
          </div>

          {/* Tabs */}
          <div className="flex border-b border-white/[0.06] px-5">
            {[
              { id: "files", label: "Files", icon: FileText },
              { id: "peers", label: "Peers", icon: Users },
              { id: "trackers", label: "Trackers", icon: Network },
            ].map((tab) => {
              const Icon = tab.icon;
              return (
                <button
                  key={tab.id}
                  onClick={() => setActiveTab(tab.id as typeof activeTab)}
                  className={cn(
                    "flex h-10 items-center gap-1.5 px-3 text-sm font-medium transition-colors rounded-t-xl -mb-px border-b-2",
                    activeTab === tab.id
                      ? "border-purple text-purple"
                      : "text-muted/70 hover:text-text hover:bg-white/[0.02]"
                  )}
                >
                  <Icon className="h-4 w-4" />
                  {tab.label}
                </button>
              );
            })}
          </div>

          {/* Content */}
          <div className="thin-scroll flex-1 overflow-y-auto p-5">
            {activeTab === "files" && (
              <div className="space-y-0">
                {details.files.map((file) => (
                  <FileRow
                    key={file.index}
                    file={file}
                    onPriorityChange={(priority) => onSetPriority(details.task_id, file.index, priority)}
                  />
                ))}
              </div>
            )}

            {activeTab === "peers" && (
              <div className="space-y-2">
                {details.peers.length === 0 ? (
                  <div className="flex flex-col items-center justify-center py-12 text-center text-muted">
                    <Users className="h-10 w-10 mb-3 opacity-30" />
                    <p>No peers connected</p>
                    <p className="text-xs mt-1">Waiting for peer discovery...</p>
                  </div>
                ) : (
                  details.peers.map((peer) => (
                    <PeerRow key={peer.ip} peer={peer} />
                  ))
                )}
              </div>
            )}

            {activeTab === "trackers" && (
              <div className="space-y-2">
                {details.trackers.length === 0 ? (
                  <div className="flex flex-col items-center justify-center py-12 text-center text-muted">
                    <Network className="h-10 w-10 mb-3 opacity-30" />
                    <p>No trackers</p>
                    <p className="text-xs mt-1">DHT/PEX only</p>
                  </div>
                ) : (
                  details.trackers.map((tracker, i) => (
                    <div
                      key={i}
                      className="flex items-center gap-3 p-3 rounded-xl border border-white/[0.06] bg-surface/60"
                    >
                      <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-white/10 bg-surface/50">
                        <Network className="h-4 w-4 text-muted" />
                      </div>
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-sm font-medium text-text">{tracker}</p>
                      </div>
                      <span className="text-[11px] text-green">Active</span>
                    </div>
                  ))
                )}
              </div>
            )}

            {/* AV Status Details */}
            {details.av_status && details.av_status !== "pending" && (
              <motion.div
                initial={{ opacity: 0, height: 0 }}
                animate={{ opacity: 1, height: "auto" }}
                className="mt-4 rounded-xl border p-4"
                style={{
                  borderColor:
                    details.av_status === "clean"
                      ? "rgba(34, 197, 94, 0.3)"
                      : details.av_status === "threat"
                      ? "rgba(239, 68, 68, 0.3)"
                      : "rgba(234, 179, 8, 0.3)",
                  backgroundColor:
                    details.av_status === "clean"
                      ? "rgba(34, 197, 94, 0.1)"
                      : details.av_status === "threat"
                      ? "rgba(239, 68, 68, 0.1)"
                      : "rgba(234, 179, 8, 0.1)",
                }}
              >
                <div className="flex items-start gap-3">
                  {details.av_status === "clean" && <ShieldCheck className="mt-0.5 h-5 w-5 text-green shrink-0" />}
                  {details.av_status === "threat" && <ShieldAlert className="mt-0.5 h-5 w-5 text-red shrink-0" />}
                  {details.av_status === "unavailable" && <AlertTriangle className="mt-0.5 h-5 w-5 text-yellow shrink-0" />}
                  <div className="flex-1">
                    <p className="font-medium text-text">
                      {details.av_status === "clean" && "Antivirus: Clean"}
                      {details.av_status === "threat" && "Antivirus: Threat Detected"}
                      {details.av_status === "unavailable" && "Antivirus: Unavailable"}
                      {details.av_status === "error" && "Antivirus: Scan Error"}
                    </p>
                    {details.av_threat_name && (
                      <p className="mt-1 text-sm text-muted">Detection: {details.av_threat_name}</p>
                    )}
                    {details.av_status === "unavailable" && (
                      <p className="mt-1 text-sm text-muted">
                        Install clamav-daemon (Linux) or ensure Windows Defender is running for antivirus scanning.
                      </p>
                    )}
                  </div>
                </div>
              </motion.div>
            )}
          </div>

          {/* Actions */}
          <div className="flex items-center justify-end gap-2 border-t border-white/[0.06] px-5 py-4">
            {details.status === "downloading" && (
              <button
                onClick={() => onPause(details.task_id)}
                className="flex items-center gap-1.5 rounded-xl border border-white/10 px-4 py-2 text-sm font-medium text-muted transition-colors hover:bg-white/5 hover:text-text"
              >
                <Pause className="h-4 w-4" />
                Pause
              </button>
            )}
            {(details.status === "paused" || details.status === "queued") && (
              <button
                onClick={() => onResume(details.task_id)}
                className="flex items-center gap-1.5 rounded-xl bg-gradient-to-r from-purple/90 to-blue/90 px-4 py-2 text-sm font-medium text-bg shadow-md shadow-purple/10 hover:brightness-110"
              >
                <Play className="h-4 w-4" />
                Resume
              </button>
            )}
            {details.status !== "cancelled" && (
              <button
                onClick={() => onCancel(details.task_id)}
                className="flex items-center gap-1.5 rounded-xl border border-red/30 bg-red/10 px-4 py-2 text-sm font-medium text-red transition-colors hover:bg-red/20"
              >
                <Trash2 className="h-4 w-4" />
                Cancel
              </button>
            )}
          </div>
        </motion.div>
      </div>
    </AnimatePresence>
  );
}
