import { useCallback, useEffect, useLayoutEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Bell, Check, Clock, Play } from "lucide-react";
import { playCompletionChime } from "./lib/audio";
import {
  completeTaskFromReminder,
  getBootstrap,
  getPendingReminders,
  hideReminderWindow,
  onTaskReminder,
  onThemeChanged,
  reminderRunTask,
  resizeReminderWindow,
  snoozeTaskReminder,
} from "./lib/tauri";
import type { TaskReminderEvent } from "./types";

const CARD_HEIGHT = 128;
const CARD_GAP = 10;
const PAD_Y = 16;

export function ReminderPopup() {
  const [isDark, setIsDark] = useState(true);
  const [reminders, setReminders] = useState<TaskReminderEvent[]>([]);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
    document.body.classList.remove("main-window");

    getBootstrap()
      .then((b) => setIsDark(b.settings.isDarkTheme))
      .catch(() => {});

    getPendingReminders()
      .then((initial) => {
        if (initial.length > 0) {
          playCompletionChime();
          setReminders((prev) => {
            const ids = new Set(prev.map((x) => x.taskId));
            return [...prev, ...initial.filter((x) => !ids.has(x.taskId))].slice(
              0,
              3,
            );
          });
        }
        setReady(true);
      })
      .catch(() => setReady(true));

    let unlistenTheme: (() => void) | undefined;
    let unlistenReminder: (() => void) | undefined;

    onThemeChanged((dark) => setIsDark(dark)).then((fn) => {
      unlistenTheme = fn;
    });
    onTaskReminder((evt) => {
      playCompletionChime();
      setReminders((prev) =>
        [evt, ...prev.filter((item) => item.taskId !== evt.taskId)].slice(0, 3),
      );
    }).then((fn) => {
      unlistenReminder = fn;
    });

    return () => {
      unlistenTheme?.();
      unlistenReminder?.();
    };
  }, []);

  useLayoutEffect(() => {
    document.documentElement.classList.toggle("dark", isDark);
  }, [isDark]);

  useEffect(() => {
    if (!ready) return;
    if (reminders.length === 0) {
      const t = window.setTimeout(() => {
        void hideReminderWindow();
      }, 200);
      return () => window.clearTimeout(t);
    }
    const targetH =
      reminders.length * CARD_HEIGHT +
      Math.max(0, reminders.length - 1) * CARD_GAP +
      PAD_Y;
    void resizeReminderWindow(targetH);
  }, [ready, reminders.length]);

  const dismiss = useCallback((taskId: string) => {
    setReminders((prev) => prev.filter((item) => item.taskId !== taskId));
  }, []);

  const handleRun = useCallback(
    async (rem: TaskReminderEvent) => {
      dismiss(rem.taskId);
      await reminderRunTask(rem.taskId);
    },
    [dismiss],
  );

  const handleSnooze = useCallback(
    async (rem: TaskReminderEvent) => {
      dismiss(rem.taskId);
      await snoozeTaskReminder(rem.taskId, 10);
    },
    [dismiss],
  );

  const handleOkay = useCallback(
    async (rem: TaskReminderEvent) => {
      dismiss(rem.taskId);
      await completeTaskFromReminder(rem.taskId);
    },
    [dismiss],
  );

  return (
    <div className="flex h-full w-full flex-col gap-2.5 bg-transparent p-2 select-none">
      <AnimatePresence initial={false}>
        {reminders.map((rem) => (
          <motion.div
            key={rem.taskId}
            initial={{ opacity: 0, x: 24, scale: 0.96 }}
            animate={{ opacity: 1, x: 0, scale: 1 }}
            exit={{ opacity: 0, x: 24, scale: 0.96 }}
            transition={{ type: "spring", stiffness: 460, damping: 34 }}
            className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4 text-[var(--fg)] shadow-md"
          >
            <div className="flex items-start gap-3">
              <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-[var(--surface-elevated)] text-[var(--fg)]">
                <Bell className="h-4 w-4 stroke-[1.8]" />
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-1.5 text-[12px] text-[var(--fg-muted)]">
                  <span className="font-medium text-[var(--fg)]">
                    {rem.isSnoozed ? "Snoozed" : "Reminder"}
                  </span>
                  {rem.reminderTime && (
                    <span className="tabular-nums">· {rem.reminderTime}</span>
                  )}
                  {rem.categoryName && (
                    <span className="truncate">· {rem.categoryName}</span>
                  )}
                </div>
                <p className="mt-0.5 truncate text-[14px] font-medium text-[var(--fg)]">
                  {rem.title}
                </p>
              </div>
            </div>

            <div className="mt-3 flex items-center justify-end gap-1.5">
              {rem.isFocusTask && (
                <button
                  type="button"
                  onClick={() => void handleRun(rem)}
                  className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg bg-[var(--primary)] px-3 text-[12px] font-medium text-[var(--primary-fg)] transition-opacity hover:opacity-90"
                >
                  <Play className="h-3 w-3 fill-current" />
                  Run
                </button>
              )}
              <button
                type="button"
                onClick={() => void handleSnooze(rem)}
                className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] px-2.5 text-[12px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)]"
              >
                <Clock className="h-3 w-3" />
                Snooze 10m
              </button>
              <button
                type="button"
                onClick={() => void handleOkay(rem)}
                className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--surface-elevated)] px-3 text-[12px] font-medium text-[var(--fg)] transition-colors hover:bg-[var(--primary)] hover:text-[var(--primary-fg)]"
              >
                <Check className="h-3.5 w-3.5 stroke-[2.2]" />
                Okay
              </button>
            </div>
          </motion.div>
        ))}
      </AnimatePresence>
    </div>
  );
}
