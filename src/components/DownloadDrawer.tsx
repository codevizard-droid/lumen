import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  AlertCircle,
  CheckCircle2,
  Download,
  FolderOpen,
  Info,
  Magnet,
  Pause,
  Play,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import type { DownloadTask, TorrentTask } from "../lib/types";
import { formatBytes, formatSpeed } from "../lib/utils";

interface Props {
  open: boolean;
  onClose: () => void;
  tasks: DownloadTask[];
  torrents: TorrentTask[];
  onPause: (id: string) => void;
  onResume: (id: string) => void;
  onCancel: (id: string) => void;
  onDelete: (id: string) => void;
  onInstall: (task: DownloadTask) => void;
  onReveal: (path: string) => void;
  onTorrentPause: (id: string) => void;
  onTorrentResume: (id: string) => void;
  onTorrentCancel: (id: string) => void;
  onTorrentDetails: (id: string) => void;
  downloadDir: string;
}

function StatusText({ task }: { task: DownloadTask }) {
  if (task.status === "downloading") {
    return (
      <span className="text-blue">
        {formatSpeed(task.speed) || "Starting..."} · {Math.round(task.progress)}%
      </span>
    );
  }
  if (task.status === "completed") {
    return <span className="text-green">Completed</span>;
  }
  if (task.status === "paused") {
    return <span className="text-yellow">Paused</span>;
  }
  if (task.status === "cancelled") {
    return <span className="text-muted">Cancelled</span>;
  }
  if (task.status === "failed") {
    return <span className="text-red">{task.error ?? "Failed"}</span>;
  }
  return <span className="text-muted">{task.status}</span>;
}

/** Cancel discards the partial file, so it asks once before doing it. */
const CONFIRM_MS = 4000;

export function DownloadDrawer({
  open,
  onClose,
  tasks,
  torrents,
  onPause,
  onResume,
  onCancel,
  onDelete,
  onInstall,
  onReveal,
  onTorrentPause,
  onTorrentResume,
  onTorrentCancel,
  onTorrentDetails,
  downloadDir,
}: Props) {
  const [confirming, setConfirming] = useState<string | null>(null);
  const confirmTimer = useRef<number | null>(null);

  const clearConfirm = () => {
    if (confirmTimer.current) window.clearTimeout(confirmTimer.current);
    confirmTimer.current = null;
    setConfirming(null);
  };

  useEffect(() => clearConfirm, []);

  // A task that finished, failed or was cancelled leaves no running transfer.
  const finished = (task: DownloadTask) =>
    task.status === "completed" ||
    task.status === "failed" ||
    task.status === "cancelled";

  const handleCancel = (id: string) => {
    if (confirming !== id) {
      clearConfirm();
      setConfirming(id);
      confirmTimer.current = window.setTimeout(() => setConfirming(null), CONFIRM_MS);
      return;
    }
    clearConfirm();
    onCancel(id);
  };

  const visibleTorrents = torrents.filter((t) => t.status !== "cancelled");
  const isEmpty = tasks.length === 0 && visibleTorrents.length === 0;

  return (
    <AnimatePresence>
      {open && (
        <>
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={onClose}
            className="fixed inset-0 z-40 bg-black/50 backdrop-blur-sm"
          />
          <motion.aside
            initial={{ x: "100%" }}
            animate={{ x: 0 }}
            exit={{ x: "100%" }}
            transition={{ type: "spring", stiffness: 320, damping: 34 }}
            className="fixed right-0 top-0 z-50 flex h-full w-full max-w-md flex-col border-l border-white/[0.06] bg-surface/95 backdrop-blur-2xl"
          >
            <div className="flex items-center justify-between border-b border-white/[0.06] px-6 py-5">
              <div>
                <h2 className="flex items-center gap-2 text-base font-semibold text-text">
                  <Download className="h-4 w-4 text-purple" />
                  Downloads
                </h2>
                <p className="mt-1 text-[11px] text-muted">
                  Saved to {downloadDir || "default folder"}
                </p>
              </div>
              <button
                onClick={onClose}
                className="rounded-xl p-2 text-muted transition-colors hover:bg-white/5 hover:text-text"
              >
                <X className="h-5 w-5" />
              </button>
            </div>

            <div className="thin-scroll flex-1 space-y-3 overflow-y-auto px-4 py-4">
              {isEmpty && (
                <div className="flex h-full flex-col items-center justify-center gap-3 text-center">
                  <div className="flex h-14 w-14 items-center justify-center rounded-2xl border border-white/[0.06] bg-surface-2">
                    <Download className="h-6 w-6 text-muted" />
                  </div>
                  <div>
                    <p className="text-sm font-medium text-text">No downloads yet</p>
                    <p className="mt-1 text-xs text-muted">
                      Search for something and hit Download.
                    </p>
                  </div>
                </div>
              )}

              {tasks.map((task) => (
                <motion.div
                  key={task.id}
                  layout
                  initial={{ opacity: 0, y: 12 }}
                  animate={{ opacity: 1, y: 0 }}
                  className="rounded-2xl border border-white/[0.06] bg-surface-2/60 p-4"
                >
                  <div className="flex items-start gap-3">
                    <div className="mt-0.5 shrink-0">
                      {task.status === "completed" ? (
                        <CheckCircle2 className="h-5 w-5 text-green" />
                      ) : task.status === "failed" ? (
                        <AlertCircle className="h-5 w-5 text-red" />
                      ) : task.status === "cancelled" ? (
                        <X className="h-5 w-5 text-muted" />
                      ) : (
                        <Download className="h-5 w-5 text-purple" />
                      )}
                    </div>
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-sm font-medium text-text" title={task.title}>
                        {task.title}
                      </p>
                      <div className="mt-1 flex items-center justify-between gap-2 text-[11px]">
                        <StatusText task={task} />
                        <span className="shrink-0 text-muted">
                          {formatBytes(task.downloaded_bytes)}
                          {task.total_bytes > 0 ? ` / ${formatBytes(task.total_bytes)}` : ""}
                        </span>
                      </div>
                      <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-surface-3">
                        <motion.div
                          className="h-full rounded-full bg-gradient-to-r from-purple to-blue"
                          initial={{ width: 0 }}
                          animate={{ width: `${task.progress}%` }}
                          transition={{ ease: "easeOut", duration: 0.3 }}
                        />
                      </div>
                    </div>
                  </div>

                  <div className="mt-3 flex items-center justify-end gap-1.5">
                    {task.status === "downloading" && (
                      <button
                        onClick={() => onPause(task.id)}
                        className="flex items-center gap-1 rounded-lg bg-yellow/10 px-2.5 py-1.5 text-[11px] font-medium text-yellow transition-colors hover:bg-yellow/20"
                      >
                        <Pause className="h-3.5 w-3.5" /> Pause
                      </button>
                    )}
                    {(task.status === "paused" || task.status === "failed") && (
                      <button
                        onClick={() => onResume(task.id)}
                        className="flex items-center gap-1 rounded-lg bg-green/10 px-2.5 py-1.5 text-[11px] font-medium text-green transition-colors hover:bg-green/20"
                      >
                        <Play className="h-3.5 w-3.5" /> Resume
                      </button>
                    )}
                    {task.status === "completed" && task.driver_hardware_id && (
                      <button
                        onClick={() => onInstall(task)}
                        title="Install this driver package (asks for administrator rights)"
                        className="flex items-center gap-1 rounded-lg bg-purple/15 px-2.5 py-1.5 text-[11px] font-medium text-purple transition-colors hover:bg-purple/25"
                      >
                        <Terminal className="h-3.5 w-3.5" /> Install
                      </button>
                    )}
                    {task.status === "completed" && (
                      <button
                        onClick={() => onReveal(task.path)}
                        className="flex items-center gap-1 rounded-lg bg-blue/10 px-2.5 py-1.5 text-[11px] font-medium text-blue transition-colors hover:bg-blue/20"
                      >
                        <FolderOpen className="h-3.5 w-3.5" /> Show file
                      </button>
                    )}
                    {(task.status === "downloading" ||
                      task.status === "paused" ||
                      task.status === "failed") && (
                      <button
                        onClick={() => handleCancel(task.id)}
                        title="Cancel and delete the partial file"
                        className={`flex items-center gap-1 rounded-lg px-2.5 py-1.5 text-[11px] font-medium transition-colors ${
                          confirming === task.id
                            ? "bg-red text-bg hover:opacity-90"
                            : "bg-red/10 text-red hover:bg-red/20"
                        }`}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        {confirming === task.id ? "Confirm cancel" : "Cancel"}
                      </button>
                    )}
                    {finished(task) && (
                      <button
                        onClick={() => onDelete(task.id)}
                        title={
                          task.status === "completed"
                            ? "Remove this entry from the list. The downloaded file stays in your folder."
                            : "Remove this entry from the list."
                        }
                        className="flex items-center gap-1 rounded-lg bg-white/5 px-2.5 py-1.5 text-[11px] font-medium text-muted transition-colors hover:bg-white/10 hover:text-text"
                      >
                        <Trash2 className="h-3.5 w-3.5" /> Delete
                      </button>
                    )}
                  </div>
                </motion.div>
              ))}

              {visibleTorrents.map((task) => {
                const active =
                  task.status === "downloading" || task.status === "seeding";
                const paused = task.status === "paused";
                const finished =
                  task.status === "completed" || task.status === "seeding";
                return (
                  <motion.div
                    key={task.id}
                    layout
                    initial={{ opacity: 0, y: 12 }}
                    animate={{ opacity: 1, y: 0 }}
                    className="rounded-2xl border border-white/[0.06] bg-surface-2/60 p-4"
                  >
                    <div className="flex items-start gap-3">
                      <div className="mt-0.5 shrink-0">
                        {finished ? (
                          <CheckCircle2 className="h-5 w-5 text-green" />
                        ) : task.status === "failed" ? (
                          <AlertCircle className="h-5 w-5 text-red" />
                        ) : (
                          <Magnet className="h-5 w-5 text-purple" />
                        )}
                      </div>
                      <div className="min-w-0 flex-1">
                        <p className="flex items-center gap-1.5 truncate text-sm font-medium text-text" title={task.name}>
                          <span className="truncate">{task.name}</span>
                          <span className="shrink-0 rounded bg-purple/15 px-1.5 py-0.5 text-[9px] font-semibold uppercase tracking-wide text-purple">
                            Torrent
                          </span>
                        </p>
                        <div className="mt-1 flex items-center justify-between gap-2 text-[11px]">
                          <span className="text-blue">
                            {active && task.download_speed > 0
                              ? `${formatSpeed(task.download_speed)}/s`
                              : paused
                                ? "Paused"
                                : finished
                                  ? "Seeding"
                                  : task.status}
                            {" · "}
                            {Math.round(task.progress)}%
                          </span>
                          <span className="shrink-0 text-muted">
                            {formatBytes(task.downloaded_bytes)}
                            {task.total_size > 0 ? ` / ${formatBytes(task.total_size)}` : ""}
                          </span>
                        </div>
                        <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-surface-3">
                          <motion.div
                            className="h-full rounded-full bg-gradient-to-r from-purple to-blue"
                            initial={{ width: 0 }}
                            animate={{ width: `${task.progress}%` }}
                            transition={{ ease: "easeOut", duration: 0.3 }}
                          />
                        </div>
                        <p className="mt-1.5 text-[10px] text-muted">
                          {task.peers_connected} peers
                          {task.upload_speed > 0 ? ` · ↑ ${formatSpeed(task.upload_speed)}/s` : ""}
                        </p>
                      </div>
                    </div>

                    <div className="mt-3 flex items-center justify-end gap-1.5">
                      <button
                        onClick={() => onTorrentDetails(task.id)}
                        className="flex items-center gap-1 rounded-lg bg-white/5 px-2.5 py-1.5 text-[11px] font-medium text-muted transition-colors hover:bg-white/10 hover:text-text"
                      >
                        <Info className="h-3.5 w-3.5" /> Details
                      </button>
                      {active && (
                        <button
                          onClick={() => onTorrentPause(task.id)}
                          className="flex items-center gap-1 rounded-lg bg-yellow/10 px-2.5 py-1.5 text-[11px] font-medium text-yellow transition-colors hover:bg-yellow/20"
                        >
                          <Pause className="h-3.5 w-3.5" /> Pause
                        </button>
                      )}
                      {(paused || task.status === "queued" || task.status === "failed") && (
                        <button
                          onClick={() => onTorrentResume(task.id)}
                          className="flex items-center gap-1 rounded-lg bg-green/10 px-2.5 py-1.5 text-[11px] font-medium text-green transition-colors hover:bg-green/20"
                        >
                          <Play className="h-3.5 w-3.5" /> Resume
                        </button>
                      )}
                      <button
                        onClick={() => onTorrentCancel(task.id)}
                        className="flex items-center gap-1 rounded-lg bg-red/10 px-2.5 py-1.5 text-[11px] font-medium text-red transition-colors hover:bg-red/20"
                      >
                        <Trash2 className="h-3.5 w-3.5" /> Remove
                      </button>
                    </div>
                  </motion.div>
                );
              })}
            </div>
          </motion.aside>
        </>
      )}
    </AnimatePresence>
  );
}
