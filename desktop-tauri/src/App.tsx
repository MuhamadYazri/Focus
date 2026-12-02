import { useCallback, useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  BarChart3,
  CheckSquare,
  Moon,
  PictureInPicture2,
  Settings,
  Sun,
  Timer,
} from "lucide-react";
import { Toaster, toast } from "sonner";
import { ReportsTab } from "./components/ReportsTab";
import { SettingsTab } from "./components/SettingsTab";
import { TasksTab } from "./components/TasksTab";
import { TimerTab } from "./components/TimerTab";
import {
  createProject,
  createTask,
  deleteProject,
  deleteTask,
  getBootstrap,
  isTauriRuntime,
  onDataChanged,
  onMiniVisibilityChanged,
  onSessionFinished,
  onThemeChanged,
  onTimerState,
  setDarkTheme,
  setMiniIslandVisible,
  setSoundVolume,
  setSoundscape,
  timerRestart,
  timerSelectTask,
  timerSetMode,
  timerSkip,
  timerStartTask,
  timerToggle,
  toggleSubtask,
  toggleTaskCompleted,
  updateSettings,
  updateTask,
} from "./lib/tauri";
import { cn, rbSpringEasing } from "./lib/utils";
import type {
  BootstrapPayload,
  DesktopSettings,
  TaskInput,
  TimerModeKey,
  TimerSnapshot,
} from "./types";

type TabId = "timer" | "tasks" | "reports" | "settings";

const TABS: { id: TabId; label: string; icon: typeof Timer }[] = [
  { id: "timer", label: "Timer", icon: Timer },
  { id: "tasks", label: "Tasks", icon: CheckSquare },
  { id: "reports", label: "Reports", icon: BarChart3 },
  { id: "settings", label: "Settings", icon: Settings },
];

const SPRING = { type: "spring" as const, stiffness: 460, damping: 34 };

const DEFAULT_SETTINGS: DesktopSettings = {
  workDuration: 25,
  shortBreakDuration: 5,
  longBreakDuration: 15,
  autoStartBreaks: false,
  autoStartPomodoros: false,
  longBreakInterval: 4,
  strictMode: false,
  soundscape: "none",
  soundVolume: 0.6,
  isDarkTheme: true,
  alwaysOnTop: false,
  dailyGoalHours: 4,
  updatedAt: 0,
};

export function App() {
  const [activeTab, setActiveTab] = useState<TabId>("timer");
  const [bootstrap, setBootstrap] = useState<BootstrapPayload | null>(null);
  const [isDark, setIsDark] = useState(true);
  const [miniVisible, setMiniVisible] = useState(false);
  const shellRef = useRef<HTMLDivElement>(null);
  const [timer, setTimer] = useState<TimerSnapshot>({
    mode: "work",
    timeLeft: 25 * 60,
    totalSecs: 25 * 60,
    isRunning: false,
    cycleCount: 1,
    activeTaskId: null,
    activeTaskTitle: null,
  });

  const playExpandFromMini = useCallback(() => {
    const el = shellRef.current;
    if (!el || typeof el.animate !== "function") return;
    el.getAnimations().forEach((a) => a.cancel());
    const spring = rbSpringEasing();
    el.animate(
      [
        {
          transform: "translate3d(0, -28px, 0) scale(0.9)",
          borderRadius: "28px",
        },
        { transform: "none", borderRadius: "0px" },
      ],
      { duration: 560, easing: spring },
    );
    el.animate([{ opacity: 0 }, { opacity: 0, offset: 0.25 }, { opacity: 1 }], {
      duration: 420,
      easing: "ease-out",
    });
  }, []);

  const applyBootstrap = useCallback((data: BootstrapPayload) => {
    setBootstrap(data);
    setTimer(data.timer);
    setIsDark(data.settings.isDarkTheme);
    setMiniVisible(data.miniVisible);
  }, []);

  const refreshBootstrap = useCallback(async () => {
    const data = await getBootstrap();
    applyBootstrap(data);
  }, [applyBootstrap]);

  useEffect(() => {
    document.body.classList.add("main-window");
    let unlistenTimer: (() => void) | undefined;
    let unlistenData: (() => void) | undefined;
    let unlistenFinished: (() => void) | undefined;
    let unlistenTheme: (() => void) | undefined;
    let unlistenMini: (() => void) | undefined;

    refreshBootstrap();

    onTimerState((snap) => setTimer(snap)).then((fn) => {
      unlistenTimer = fn;
    });
    onDataChanged(() => {
      refreshBootstrap();
    }).then((fn) => {
      unlistenData = fn;
    });
    onSessionFinished((evt) => {
      toast.success(evt.title, { description: evt.message });
    }).then((fn) => {
      unlistenFinished = fn;
    });
    onThemeChanged((dark) => setIsDark(dark)).then((fn) => {
      unlistenTheme = fn;
    });
    onMiniVisibilityChanged((vis) => {
      setMiniVisible(vis);
      if (!vis) {
        requestAnimationFrame(() => {
          playExpandFromMini();
        });
      }
    }).then((fn) => {
      unlistenMini = fn;
    });

    return () => {
      unlistenTimer?.();
      unlistenData?.();
      unlistenFinished?.();
      unlistenTheme?.();
      unlistenMini?.();
    };
  }, [refreshBootstrap]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", isDark);
  }, [isDark]);

  // Browser preview fallback tick when running outside Tauri
  useEffect(() => {
    if (isTauriRuntime() || !timer.isRunning) return;
    const id = window.setInterval(() => {
      setTimer((prev) =>
        prev.timeLeft > 0 ? { ...prev, timeLeft: prev.timeLeft - 1 } : prev,
      );
    }, 1000);
    return () => window.clearInterval(id);
  }, [timer.isRunning]);

  const handleTogglePlay = useCallback(async () => {
    if (!isTauriRuntime()) {
      setTimer((t) => ({ ...t, isRunning: !t.isRunning }));
      return;
    }
    setTimer(await timerToggle());
  }, []);

  const handleRestart = useCallback(async () => {
    if (!isTauriRuntime()) {
      setTimer((t) => ({ ...t, isRunning: false, timeLeft: t.totalSecs }));
      return;
    }
    setTimer(await timerRestart());
  }, []);

  const handleSkip = useCallback(async () => {
    if (!isTauriRuntime()) {
      const next: TimerModeKey =
        timer.mode === "work" ? "short_break" : "work";
      const secs = next === "work" ? 25 * 60 : 5 * 60;
      setTimer((t) => ({
        ...t,
        mode: next,
        isRunning: false,
        timeLeft: secs,
        totalSecs: secs,
      }));
      return;
    }
    setTimer(await timerSkip());
  }, [timer.mode]);

  const handleModeChange = useCallback(async (mode: TimerModeKey) => {
    if (!isTauriRuntime()) {
      const secs =
        mode === "work" ? 25 * 60 : mode === "short_break" ? 5 * 60 : 15 * 60;
      setTimer((t) => ({
        ...t,
        mode,
        isRunning: false,
        timeLeft: secs,
        totalSecs: secs,
      }));
      return;
    }
    setTimer(await timerSetMode(mode));
  }, []);

  const handleToggleMini = useCallback(async () => {
    const next = !miniVisible;
    try {
      if (next) {
        const el = shellRef.current;
        if (el && typeof el.animate === "function") {
          el.getAnimations().forEach((a) => a.cancel());
          el.animate([{ opacity: 1 }, { opacity: 0 }], {
            duration: 140,
            easing: "cubic-bezier(0.2, 0, 0.4, 1)",
            fill: "forwards",
          });
          const exitAnim = el.animate(
            [
              { transform: "none", borderRadius: "0px" },
              {
                transform: "translate3d(0, -24px, 0) scale(0.92)",
                borderRadius: "28px",
              },
            ],
            {
              duration: 190,
              easing: "cubic-bezier(0.4, 0, 1, 1)",
              fill: "forwards",
            },
          );
          await exitAnim.finished.catch(() => {});
        }
        const result = await setMiniIslandVisible(true);
        setMiniVisible(result);
        if (el) el.getAnimations().forEach((a) => a.cancel());
      } else {
        const result = await setMiniIslandVisible(false);
        setMiniVisible(result);
      }
    } catch (err) {
      if (shellRef.current) {
        shellRef.current.getAnimations().forEach((a) => a.cancel());
      }
      toast.error(String(err));
    }
  }, [miniVisible]);

  // Global keyboard shortcuts (Space, R, 1-4, Ctrl+M)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      const isEditing =
        tag === "INPUT" ||
        tag === "TEXTAREA" ||
        tag === "SELECT" ||
        (e.target as HTMLElement | null)?.isContentEditable;

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "m") {
        e.preventDefault();
        handleToggleMini();
        return;
      }
      if (isEditing) return;

      if (e.code === "Space") {
        e.preventDefault();
        handleTogglePlay();
      } else if (e.key.toLowerCase() === "r" && !e.ctrlKey && !e.metaKey) {
        e.preventDefault();
        handleRestart();
      } else if (e.key === "1") {
        setActiveTab("timer");
      } else if (e.key === "2") {
        setActiveTab("tasks");
      } else if (e.key === "3") {
        setActiveTab("reports");
      } else if (e.key === "4") {
        setActiveTab("settings");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleToggleMini, handleTogglePlay, handleRestart]);

  const handleToggleTheme = async () => {
    const next = !isDark;
    setIsDark(next);
    await setDarkTheme(next);
  };

  const settings = bootstrap?.settings ?? DEFAULT_SETTINGS;
  const tasks = bootstrap?.tasks ?? [];
  const projects = bootstrap?.projects ?? [];
  const sessions = bootstrap?.sessions ?? [];

  return (
    <div
      ref={shellRef}
      className="flex h-full flex-col overflow-hidden bg-[var(--bg)] text-[var(--fg)]"
    >
      <Toaster
        position="bottom-right"
        theme={isDark ? "dark" : "light"}
        richColors={false}
      />

      {/* Top Navigation Bar */}
      <header className="flex h-15 shrink-0 items-center justify-between border-b border-[var(--border)] px-6">
        <div className="flex items-center gap-2.5">
          <div className="h-2.5 w-2.5 rounded-full bg-[var(--accent-orange)]" />
          <span className="text-[16px] font-semibold tracking-tight">Focus</span>
        </div>

        <nav className="relative flex items-center gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
          {TABS.map((tab) => {
            const Icon = tab.icon;
            const active = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                onClick={() => setActiveTab(tab.id)}
                className={cn(
                  "relative z-10 flex h-8 items-center gap-2 rounded-lg px-3.5 text-[13.5px] font-medium transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/20",
                  active
                    ? "text-[var(--primary-fg)]"
                    : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                )}
              >
                {active && (
                  <motion.span
                    layoutId="top-nav-pill"
                    transition={SPRING}
                    className="absolute inset-0 -z-10 rounded-lg bg-[var(--primary)] shadow-xs"
                  />
                )}
                <Icon className="h-4 w-4 stroke-[1.6]" />
                <span>{tab.label}</span>
              </button>
            );
          })}
        </nav>

        <div className="flex items-center gap-2">
          <motion.button
            whileTap={{ scale: 0.96 }}
            onClick={handleToggleMini}
            title="Mini Island (Ctrl+M)"
            className={cn(
              "flex h-9 items-center gap-1.5 rounded-lg border px-3 text-[13px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/20",
              miniVisible
                ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
            )}
          >
            <PictureInPicture2 className="h-4 w-4 stroke-[1.6]" />
            <span>Mini</span>
          </motion.button>

          <motion.button
            whileTap={{ scale: 0.94 }}
            onClick={handleToggleTheme}
            aria-label="Toggle theme"
            className="flex h-9 w-9 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/20"
          >
            {isDark ? (
              <Sun className="h-4 w-4 stroke-[1.6]" />
            ) : (
              <Moon className="h-4 w-4 stroke-[1.6]" />
            )}
          </motion.button>
        </div>
      </header>

      {/* Main Content */}
      <main className="relative flex min-h-0 flex-1 overflow-hidden p-6">
        <AnimatePresence mode="wait">
          {activeTab === "timer" && (
            <motion.div
              key="timer"
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -8 }}
              transition={{ duration: 0.16, ease: "easeOut" }}
              className="flex h-full w-full"
            >
              <TimerTab
                timer={timer}
                settings={settings}
                tasks={tasks}
                projects={projects}
                sessions={sessions}
                onTogglePlay={handleTogglePlay}
                onRestart={handleRestart}
                onSkip={handleSkip}
                onModeChange={handleModeChange}
                onSelectTask={async (id) => {
                  if (!isTauriRuntime()) return;
                  setTimer(await timerSelectTask(id));
                }}
                onToggleSubtask={async (taskId, subId) => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(await toggleSubtask(taskId, subId));
                }}
                onSetSoundscape={async (s) => {
                  if (!isTauriRuntime()) return;
                  const nextSettings = await setSoundscape(s);
                  setBootstrap((prev) =>
                    prev ? { ...prev, settings: nextSettings } : prev,
                  );
                }}
                onSetSoundVolume={async (v) => {
                  if (!isTauriRuntime()) return;
                  const nextSettings = await setSoundVolume(v);
                  setBootstrap((prev) =>
                    prev ? { ...prev, settings: nextSettings } : prev,
                  );
                }}
                onToggleStrictMode={async () => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(
                    await updateSettings({
                      ...settings,
                      strictMode: !settings.strictMode,
                    }),
                  );
                }}
              />
            </motion.div>
          )}

          {activeTab === "tasks" && (
            <motion.div
              key="tasks"
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -8 }}
              transition={{ duration: 0.16, ease: "easeOut" }}
              className="flex h-full w-full"
            >
              <TasksTab
                tasks={tasks}
                projects={projects}
                activeTaskId={timer.activeTaskId}
                onCreateTask={async (input: TaskInput) => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(await createTask(input));
                }}
                onUpdateTask={async (id: string, input: TaskInput) => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(await updateTask(id, input));
                }}
                onToggleCompleted={async (id: string) => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(await toggleTaskCompleted(id));
                }}
                onToggleSubtask={async (taskId: string, subId: string) => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(await toggleSubtask(taskId, subId));
                }}
                onDeleteTask={async (id: string) => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(await deleteTask(id));
                  toast.success("Task deleted");
                }}
                onStartTask={async (id: string) => {
                  if (!isTauriRuntime()) return;
                  setTimer(await timerStartTask(id));
                  setActiveTab("timer");
                }}
                onCreateProject={async (name: string, color: string) => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(await createProject(name, color));
                  toast.success(`Category "${name}" added`);
                }}
                onDeleteProject={async (id: string) => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(await deleteProject(id));
                  toast.success("Category removed");
                }}
              />
            </motion.div>
          )}

          {activeTab === "reports" && (
            <motion.div
              key="reports"
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -8 }}
              transition={{ duration: 0.16, ease: "easeOut" }}
              className="flex h-full w-full"
            >
              <ReportsTab
                sessions={sessions}
                projects={projects}
                settings={settings}
              />
            </motion.div>
          )}

          {activeTab === "settings" && (
            <motion.div
              key="settings"
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -8 }}
              transition={{ duration: 0.16, ease: "easeOut" }}
              className="flex h-full w-full"
            >
              <SettingsTab
                settings={settings}
                syncState={
                  bootstrap?.syncState ?? {
                    cloudSyncEnabled: false,
                    cloudDirty: false,
                    cloudLastServerRev: 0,
                    cloudDatasetEpoch: 0,
                    cloudPendingReplace: false,
                  }
                }
                cloudStatus={bootstrap?.cloudStatus ?? "disabled"}
                lanIp={bootstrap?.lanIp ?? "127.0.0.1"}
                deviceName={bootstrap?.deviceName ?? "Focus Desktop"}
                appVersion={bootstrap?.appVersion ?? "1.0.2"}
                onUpdateSettings={async (next) => {
                  if (!isTauriRuntime()) return;
                  applyBootstrap(await updateSettings(next));
                }}
                onApplyBootstrap={applyBootstrap}
              />
            </motion.div>
          )}
        </AnimatePresence>
      </main>
    </div>
  );
}
