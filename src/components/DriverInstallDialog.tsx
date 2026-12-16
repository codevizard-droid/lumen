import { useEffect, useRef } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  AlertTriangle,
  CheckCircle2,
  Loader2,
  ShieldAlert,
  Terminal,
  X,
} from "lucide-react";
import type { InstallOutcome, InstallPlan } from "../lib/types";

interface Props {
  /** The plan from `prepare_driver_install`; null while nothing is being prepared. */
  plan: InstallPlan | null;
  installing: boolean;
  stage: string | null;
  logs: string[];
  outcome: InstallOutcome | null;
  error: string | null;
  onConfirm: () => void;
  onClose: () => void;
}

const STAGE_LABELS: Record<string, string> = {
  resolving: "Перевіряю актуальну версію пакета…",
  downloading: "Завантажую пакет…",
  installing: "Встановлюю від імені root…",
  terminal: "Відкриваю термінал для встановлення…",
};

export function DriverInstallDialog({
  plan,
  installing,
  stage,
  logs,
  outcome,
  error,
  onConfirm,
  onClose,
}: Props) {
  const logRef = useRef<HTMLDivElement | null>(null);
  const open = plan !== null || error !== null;

  useEffect(() => {
    if (logRef.current) logRef.current.scrollTop = logRef.current.scrollHeight;
  }, [logs]);

  return (
    <AnimatePresence>
      {open && (
        <div className="fixed inset-0 z-[70] flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm">
          <motion.div
            initial={{ opacity: 0, scale: 0.96 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.96 }}
            className="w-full max-w-xl rounded-2xl border border-border/80 bg-surface/95 p-6 shadow-2xl backdrop-blur-md"
          >
            <div className="flex items-center justify-between border-b border-border/40 pb-3">
              <div className="flex items-center gap-2">
                <ShieldAlert className="h-5 w-5 text-amber-400" />
                <h3 className="font-semibold text-text">Встановлення драйвера</h3>
              </div>
              <button
                onClick={onClose}
                disabled={installing}
                title={installing ? "Зачекайте, встановлення виконується" : "Закрити"}
                className="rounded-lg p-1 text-muted transition hover:bg-surface/80 hover:text-text disabled:cursor-not-allowed disabled:opacity-40"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            {/* Confirmation: the user sees exactly what will run. */}
            {plan && !installing && !outcome && !error && (
              <div className="mt-4 space-y-3 text-xs">
                <div className="grid grid-cols-2 gap-3">
                  <div className="col-span-2">
                    <span className="text-muted">Пакет:</span>
                    <p className="mt-0.5 font-medium text-text break-all">{plan.title}</p>
                  </div>
                  <div>
                    <span className="text-muted">Версія:</span>
                    <p className="mt-0.5 font-medium text-text">{plan.version || "Не вказано"}</p>
                  </div>
                  <div>
                    <span className="text-muted">Джерело:</span>
                    <p className="mt-0.5 font-medium text-text">{plan.source}</p>
                  </div>
                </div>

                <div>
                  <span className="text-muted">Команда:</span>
                  <div className="mt-1 rounded-lg border border-border/40 bg-bg/60 p-2 font-mono text-[11px] text-purple/90 break-all">
                    {plan.command}
                  </div>
                  <p className="mt-1 text-[11px] text-muted">
                    {plan.downloaded
                      ? "Файл уже завантажено. Встановлюється саме він."
                      : "Спершу пакет буде завантажено, потім встановлено. Команда в журналі покаже фактичний шлях."}
                  </p>
                </div>

                <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 p-3 text-amber-200">
                  <p className="flex items-center gap-1.5 font-medium">
                    <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                    Це змінить систему від імені root
                  </p>
                  <ul className="mt-1.5 list-disc space-y-1 pl-5 text-[11px] text-amber-200/80">
                    <li>Lumen повторно перевірить актуальну версію перед встановленням.</li>
                    <li>Буде запитано пароль адміністратора (pkexec або термінал).</li>
                    <li>Після встановлення потрібне перезавантаження; Lumen не робить його сам.</li>
                  </ul>
                </div>

                <div className="flex justify-end gap-2 pt-1">
                  <button
                    onClick={onClose}
                    className="rounded-xl border border-border/60 bg-surface px-4 py-2 text-xs font-medium text-muted transition hover:text-text"
                  >
                    Скасувати
                  </button>
                  <button
                    onClick={onConfirm}
                    className="flex items-center gap-2 rounded-xl bg-gradient-to-r from-purple to-blue px-4 py-2 text-xs font-semibold text-bg shadow-md transition hover:opacity-90"
                  >
                    <Terminal className="h-3.5 w-3.5" />
                    Встановити
                  </button>
                </div>
              </div>
            )}

            {/* Progress and log while the install runs. */}
            {installing && (
              <div className="mt-4 space-y-3 text-xs">
                <div className="flex items-center gap-2 text-text">
                  <Loader2 className="h-4 w-4 animate-spin text-purple" />
                  <span>{STAGE_LABELS[stage ?? ""] ?? "Виконую…"}</span>
                </div>
                <div
                  ref={logRef}
                  className="thin-scroll max-h-64 min-h-24 overflow-y-auto rounded-lg border border-border/40 bg-black/50 p-3 font-mono text-[11px] leading-relaxed text-emerald-200/90 whitespace-pre-wrap break-all"
                >
                  {logs.length > 0 ? logs.join("\n") : "Очікую вивід інсталятора…"}
                </div>
                <p className="text-[11px] text-muted">
                  Не закривайте вікно, доки встановлення не завершиться. Якщо відкрився термінал,
                  введіть пароль там.
                </p>
              </div>
            )}

            {/* Outcome. */}
            {outcome && !installing && (
              <div className="mt-4 space-y-3 text-xs">
                <div
                  className={`flex items-start gap-2 rounded-xl border p-3 ${
                    outcome.status === "installed"
                      ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                      : outcome.status === "manual"
                        ? "border-amber-500/30 bg-amber-500/10 text-amber-200"
                        : "border-red-500/30 bg-red-500/10 text-red-300"
                  }`}
                >
                  {outcome.status === "installed" ? (
                    <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" />
                  ) : (
                    <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
                  )}
                  <div>
                    <p className="font-medium">
                      {outcome.status === "installed"
                        ? "Встановлено"
                        : outcome.status === "manual"
                          ? "Потрібна ручна дія"
                          : "Не вдалося встановити"}
                    </p>
                    <p className="mt-1 whitespace-pre-wrap break-all opacity-90">
                      {outcome.message}
                    </p>
                  </div>
                </div>

                {logs.length > 0 && (
                  <details className="rounded-lg border border-border/40 bg-bg/50 p-2">
                    <summary className="cursor-pointer text-muted">Повний журнал</summary>
                    <div className="thin-scroll mt-2 max-h-48 overflow-y-auto font-mono text-[11px] text-text/80 whitespace-pre-wrap break-all">
                      {logs.join("\n")}
                    </div>
                  </details>
                )}

                <div className="flex justify-end">
                  <button
                    onClick={onClose}
                    className="rounded-xl bg-purple px-4 py-2 text-xs font-semibold text-bg hover:opacity-90"
                  >
                    Закрити
                  </button>
                </div>
              </div>
            )}

            {/* Error before or during the install. */}
            {error && !installing && (
              <div className="mt-4 space-y-3 text-xs">
                <div className="flex items-start gap-2 rounded-xl border border-red-500/30 bg-red-500/10 p-3 text-red-300">
                  <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
                  <p className="whitespace-pre-wrap break-all">{error}</p>
                </div>
                {logs.length > 0 && (
                  <div className="thin-scroll max-h-48 overflow-y-auto rounded-lg border border-border/40 bg-black/50 p-3 font-mono text-[11px] text-text/80 whitespace-pre-wrap break-all">
                    {logs.join("\n")}
                  </div>
                )}
                <div className="flex justify-end">
                  <button
                    onClick={onClose}
                    className="rounded-xl bg-purple px-4 py-2 text-xs font-semibold text-bg hover:opacity-90"
                  >
                    Закрити
                  </button>
                </div>
              </div>
            )}
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
