import {
  Suspense,
  lazy,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  BarChart3,
  Bell,
  Check,
  CheckSquare,
  Clock,
  Minus,
  Moon,
  PictureInPicture2,
  Play,
  Settings,
  Sun,
  Timer,
  X,
} from "lucide-react";
import { AppToaster, appToast as toast } from "./components/AppToaster";
import { CommandPalette } from "./components/CommandPalette";
import { GooeyNav, type GooeyNavItem } from "./components/GooeyNav";
import { SettingsTab } from "./components/SettingsTab";
import { TasksTab } from "./components/TasksTab";
import { TimerTab } from "./components/TimerTab";

const ReportsTab = lazy(() =>
  import("./components/ReportsTab").then((m) => ({ default: m.ReportsTab })),
);
import { playCompletionChime, syncSoundscapeAudio } from "./lib/audio";
import {
  completeTaskFromReminder,
  createProject,
  createTask,
  deleteProject,
  deleteTask,
  getBootstrap,
  isTauriRuntime,
  onDataChanged,
  onMiniVisibilityChanged,
  onSessionFinished,
  onTaskReminder,
  onThemeChanged,
  onTimerState,
  setDarkTheme,
  setMiniIslandVisible,
  setSoundVolume,
  setSoundscape,
  snoozeTaskReminder,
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
  windowClose,
  windowMinimize,
} from "./lib/tauri";
import type {
  BootstrapPayload,
  DesktopSettings,
  ProjectItem,
  SessionItem,
  SyncStateItem,
  TaskInput,
  TaskItem,
  TaskReminderEvent,
  TimerModeKey,
  TimerSnapshot,
} from "./types";

type TabId = "timer" | "tasks" | "reports" | "settings";

const TAB_IDS: TabId[] = ["timer", "tasks", "reports", "settings"];

const GOOEY_NAV_ITEMS: GooeyNavItem[] = [
  { label: "Timer", icon: <Timer className="stroke-[1.7]" /> },
  { label: "Tasks", icon: <CheckSquare className="stroke-[1.7]" /> },
  { label: "Reports", icon: <BarChart3 className="stroke-[1.7]" /> },
  { label: "Settings", icon: <Settings className="stroke-[1.7]" /> },
];

const EMPTY_TASKS: TaskItem[] = [];
const EMPTY_PROJECTS: ProjectItem[] = [];
const EMPTY_SESSIONS: SessionItem[] = [];
const DEFAULT_SYNC_STATE: SyncStateItem = {
  cloudSyncEnabled: false,
  cloudDirty: false,
  cloudLastServerRev: 0,
  cloudDatasetEpoch: 0,
  cloudPendingReplace: false,
};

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
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [pendingReminders, setPendingReminders] = useState<TaskReminderEvent[]>(
    [],
  );
  const [timer, setTimer] = useState<TimerSnapshot>({
    mode: "work",
    timeLeft: 25 * 60,
    totalSecs: 25 * 60,
    isRunning: false,
    cycleCount: 1,
    activeTaskId: null,
    activeTaskTitle: null,
  });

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
    let unlistenReminder: (() => void) | undefined;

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
      playCompletionChime();
      toast.success(evt.title, { description: evt.message });
    }).then((fn) => {
      unlistenFinished = fn;
    });
    onThemeChanged((dark) => setIsDark(dark)).then((fn) => {
      unlistenTheme = fn;
    });
    onMiniVisibilityChanged((vis) => {
      setMiniVisible(vis);
    }).then((fn) => {
      unlistenMini = fn;
    });
    onTaskReminder((evt) => {
      playCompletionChime();
      setPendingReminders((prev) => [
        evt,
        ...prev.filter((item) => item.taskId !== evt.taskId),
      ]);
    }).then((fn) => {
      unlistenReminder = fn;
    });

    return () => {
      unlistenTimer?.();
      unlistenData?.();
      unlistenFinished?.();
      unlistenTheme?.();
      unlistenMini?.();
      unlistenReminder?.();
    };
  }, [refreshBootstrap]);

  const handleReminderRun = useCallback(async (evt: TaskReminderEvent) => {
    setPendingReminders((prev) =>
      prev.filter((item) => item.taskId !== evt.taskId),
    );
    if (isTauriRuntime()) {
      setTimer(await timerSelectTask(evt.taskId));
    }
    setActiveTab("timer");
  }, []);

  const handleReminderSnooze = useCallback(async (evt: TaskReminderEvent) => {
    setPendingReminders((prev) =>
      prev.filter((item) => item.taskId !== evt.taskId),
    );
    if (isTauriRuntime()) {
      await snoozeTaskReminder(evt.taskId, 10);
    }
    toast.info("Snoozed for 10 minutes", { description: evt.title });
  }, []);

  const handleReminderOkay = useCallback(
    async (evt: TaskReminderEvent) => {
      setPendingReminders((prev) =>
        prev.filter((item) => item.taskId !== evt.taskId),
      );
      if (isTauriRuntime()) {
        applyBootstrap(await completeTaskFromReminder(evt.taskId));
      }
      toast.success("Task completed", { description: evt.title });
    },
    [applyBootstrap],
  );

  useLayoutEffect(() => {
    const root = document.documentElement;
    root.classList.add("theme-switching");
    root.classList.toggle("dark", isDark);
    void root.offsetHeight;
    let raf2 = 0;
    const raf1 = requestAnimationFrame(() => {
      raf2 = requestAnimationFrame(() => {
        root.classList.remove("theme-switching");
      });
    });
    return () => {
      cancelAnimationFrame(raf1);
      cancelAnimationFrame(raf2);
    };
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
      const next: TimerModeKey = timer.mode === "work" ? "short_break" : "work";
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
      const result = await setMiniIslandVisible(next);
      setMiniVisible(result);
    } catch (err) {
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

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
        return;
      }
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
  const tasks = bootstrap?.tasks ?? EMPTY_TASKS;
  const projects = bootstrap?.projects ?? EMPTY_PROJECTS;
  const sessions = bootstrap?.sessions ?? EMPTY_SESSIONS;
  const syncState = bootstrap?.syncState ?? DEFAULT_SYNC_STATE;

  const settingsRef = useRef(settings);
  settingsRef.current = settings;

  const handleSelectTask = useCallback(async (id: string | null) => {
    if (!isTauriRuntime()) return;
    setTimer(await timerSelectTask(id));
  }, []);

  const handleToggleSubtask = useCallback(
    async (taskId: string, subId: string) => {
      if (!isTauriRuntime()) return;
      applyBootstrap(await toggleSubtask(taskId, subId));
    },
    [applyBootstrap],
  );

  const handleSetSoundscape = useCallback(async (s: string) => {
    if (!isTauriRuntime()) return;
    const nextSettings = await setSoundscape(s);
    setBootstrap((prev) => (prev ? { ...prev, settings: nextSettings } : prev));
  }, []);

  const handleSetSoundVolume = useCallback(async (v: number) => {
    if (!isTauriRuntime()) return;
    const nextSettings = await setSoundVolume(v);
    setBootstrap((prev) => (prev ? { ...prev, settings: nextSettings } : prev));
  }, []);

  const handleToggleStrictMode = useCallback(async () => {
    if (!isTauriRuntime()) return;
    const cur = settingsRef.current;
    applyBootstrap(
      await updateSettings({
        ...cur,
        strictMode: !cur.strictMode,
      }),
    );
  }, [applyBootstrap]);

  const handleCreateTask = useCallback(
    async (input: TaskInput) => {
      if (!isTauriRuntime()) return;
      applyBootstrap(await createTask(input));
    },
    [applyBootstrap],
  );

  const handleUpdateTask = useCallback(
    async (id: string, input: TaskInput) => {
      if (!isTauriRuntime()) return;
      applyBootstrap(await updateTask(id, input));
    },
    [applyBootstrap],
  );

  const tasksRef = useRef(tasks);
  tasksRef.current = tasks;

  const handleToggleCompleted = useCallback(
    async (id: string) => {
      if (!isTauriRuntime()) return;
      const snap = tasksRef.current.find((t) => t.id === id);
      applyBootstrap(await toggleTaskCompleted(id));
      if (snap) {
        toast.success(snap.completed ? "Task reopened" : "Task completed", {
          description: snap.title,
          actionLabel: "Undo",
          onAction: async () => {
            applyBootstrap(await toggleTaskCompleted(id));
          },
        });
      }
    },
    [applyBootstrap],
  );

  const handleDeleteTask = useCallback(
    async (id: string) => {
      if (!isTauriRuntime()) return;
      const snap = tasksRef.current.find((t) => t.id === id);
      applyBootstrap(await deleteTask(id));
      if (snap) {
        const restoreInput: TaskInput = {
          title: snap.title,
          projectId: snap.projectId ?? null,
          scheduleType: snap.scheduleType,
          scheduledDate: snap.scheduledDate ?? null,
          weeklyDaysCsv: snap.weeklyDaysCsv ?? "",
          priority: snap.priority,
          estimatedPomos: snap.estimatedPomos,
          durationMinutes: snap.durationMinutes ?? null,
          subtasksJson: snap.subtasksJson,
        };
        toast.info("Task shredded", {
          description: snap.title,
          actionLabel: "Undo",
          onAction: async () => {
            applyBootstrap(await createTask(restoreInput));
          },
        });
      } else {
        toast.info("Task deleted");
      }
    },
    [applyBootstrap],
  );

  const handleStartTask = useCallback(async (id: string) => {
    if (!isTauriRuntime()) return;
    setTimer(await timerStartTask(id));
    setActiveTab("timer");
  }, []);

  const handleCreateProject = useCallback(
    async (name: string, color: string) => {
      if (!isTauriRuntime()) return;
      applyBootstrap(await createProject(name, color));
      toast.success(`Category "${name}" added`);
    },
    [applyBootstrap],
  );

  const handleDeleteProject = useCallback(
    async (id: string) => {
      if (!isTauriRuntime()) return;
      applyBootstrap(await deleteProject(id));
      toast.info("Category removed");
    },
    [applyBootstrap],
  );

  const handleUpdateSettings = useCallback(
    async (next: DesktopSettings) => {
      if (!isTauriRuntime()) return;
      applyBootstrap(await updateSettings(next));
    },
    [applyBootstrap],
  );

  const handleGooeyTabChange = useCallback((index: number) => {
    const next = TAB_IDS[index];
    if (next) setActiveTab(next);
  }, []);

  useEffect(() => {
    syncSoundscapeAudio(settings.soundscape, settings.soundVolume);
  }, [settings.soundscape, settings.soundVolume]);

  return (
    <div className="relative flex h-full flex-col overflow-hidden bg-[var(--bg)] text-[var(--fg)]">
      <AppToaster />
      <div className="pointer-events-none fixed top-16 right-5 z-50 flex w-[340px] max-w-[calc(100vw-2.5rem)] flex-col gap-2.5">
        <AnimatePresence initial={false}>
          {pendingReminders.map((rem) => (
            <motion.div
              key={rem.taskId}
              initial={{ opacity: 0, y: -12, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -8, scale: 0.96 }}
              transition={{ type: "spring", stiffness: 460, damping: 32 }}
              className="pointer-events-auto rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4 shadow-lg"
            >
              <div className="flex items-start gap-3">
                <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-[var(--surface-elevated)] text-[var(--fg)]">
                  <Bell className="h-4 w-4 stroke-[1.8]" />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2 text-[12px] text-[var(--fg-muted)]">
                    <span className="font-medium text-[var(--fg)]">
                      {rem.isSnoozed ? "Snoozed reminder" : "Reminder"}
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
                    onClick={() => void handleReminderRun(rem)}
                    className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--primary)] px-3 text-[12px] font-medium text-[var(--primary-fg)] transition-opacity hover:opacity-90"
                  >
                    <Play className="h-3 w-3 fill-current" />
                    Run
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => void handleReminderSnooze(rem)}
                  className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] px-2.5 text-[12px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)]"
                >
                  <Clock className="h-3 w-3" />
                  Snooze 10m
                </button>
                <button
                  type="button"
                  onClick={() => void handleReminderOkay(rem)}
                  className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--surface-elevated)] px-3 text-[12px] font-medium text-[var(--fg)] transition-colors hover:bg-[var(--primary)] hover:text-[var(--primary-fg)]"
                >
                  <Check className="h-3.5 w-3.5 stroke-[2.2]" />
                  Okay
                </button>
              </div>
            </motion.div>
          ))}
        </AnimatePresence>
      </div>
      <CommandPalette
        open={paletteOpen}
        onOpenChange={setPaletteOpen}
        tasks={tasks}
        projects={projects}
        isRunning={timer.isRunning}
        isDark={isDark}
        strictMode={settings.strictMode}
        onNavigate={setActiveTab}
        onStartTask={handleStartTask}
        onTogglePlay={handleTogglePlay}
        onRestart={handleRestart}
        onSkip={handleSkip}
        onToggleMini={handleToggleMini}
        onToggleStrict={handleToggleStrictMode}
        onToggleTheme={handleToggleTheme}
      />

      <div className="flex h-full min-h-0 w-full flex-col">
        {/* Frameless Custom Titlebar + Top Navigation Bar */}
        <header className="relative z-20 flex h-15 shrink-0 items-center justify-between border-b border-[var(--border)] px-5 select-none">
          <div className="flex items-center gap-2.5">
            <span className="text-[16px] font-semibold tracking-tight">
              Focus
            </span>
          </div>

          <GooeyNav
            items={GOOEY_NAV_ITEMS}
            activeIndex={Math.max(0, TAB_IDS.indexOf(activeTab))}
            onChange={handleGooeyTabChange}
            theme={isDark ? "dark" : "light"}
            size="sm"
            spread={0}
            animationTime={200}
            timeVariance={600}
            gooeyness={1}
          />

          <div className="flex items-center gap-2">
            <motion.button
              type="button"
              whileTap={{ scale: 0.96 }}
              onClick={handleToggleMini}
              title="Mini Island (Ctrl+M)"
              className="flex h-9 items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-3 text-[13px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/20"
            >
              <PictureInPicture2 className="h-4 w-4 stroke-[1.6]" />
              <span>Mini</span>
            </motion.button>

            <motion.button
              type="button"
              whileTap={{ scale: 0.94 }}
              onClick={handleToggleTheme}
              aria-label="Toggle theme"
              className="flex h-9 w-9 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/20"
            >
              {isDark ? (
                <Sun className="h-4 w-4 stroke-[1.8]" />
              ) : (
                <Moon className="h-4 w-4 stroke-[1.8]" />
              )}
            </motion.button>

            <span className="mx-1 h-4 w-px bg-[var(--border)]" />

            <div className="flex items-center gap-0.5">
              <button
                type="button"
                title="Hide"
                aria-label="Hide"
                onClick={() => {
                  if (isTauriRuntime()) void windowMinimize();
                }}
                className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface)] hover:text-[var(--fg)]"
              >
                <Minus className="h-3.5 w-3.5 stroke-[1.6]" />
              </button>
              <button
                type="button"
                title="Close"
                aria-label="Close"
                onClick={() => {
                  if (isTauriRuntime()) void windowClose();
                }}
                className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--fg-muted)] transition-colors hover:bg-[#ef4444]/15 hover:text-[#ef4444]"
              >
                <X className="h-4 w-4 stroke-[1.6]" />
              </button>
            </div>
          </div>
        </header>

        {/* Main Content */}
        <main className="relative flex min-h-0 flex-1 overflow-hidden p-6">
          {activeTab === "timer" && (
            <motion.div
              key="timer"
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.12, ease: "easeOut" }}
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
                onSelectTask={handleSelectTask}
                onToggleSubtask={handleToggleSubtask}
                onSetSoundscape={handleSetSoundscape}
                onSetSoundVolume={handleSetSoundVolume}
                onToggleStrictMode={handleToggleStrictMode}
              />
            </motion.div>
          )}

          {activeTab === "tasks" && (
            <motion.div
              key="tasks"
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.12, ease: "easeOut" }}
              className="flex h-full w-full"
            >
              <TasksTab
                tasks={tasks}
                projects={projects}
                activeTaskId={timer.activeTaskId}
                isTimerRunning={timer.isRunning}
                onCreateTask={handleCreateTask}
                onUpdateTask={handleUpdateTask}
                onToggleCompleted={handleToggleCompleted}
                onToggleSubtask={handleToggleSubtask}
                onDeleteTask={handleDeleteTask}
                onStartTask={handleStartTask}
                onTogglePlay={handleTogglePlay}
                onCreateProject={handleCreateProject}
                onDeleteProject={handleDeleteProject}
              />
            </motion.div>
          )}

          {activeTab === "reports" && (
            <motion.div
              key="reports"
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.12, ease: "easeOut" }}
              className="flex h-full w-full"
            >
              <Suspense
                fallback={
                  <div className="flex h-full w-full items-center justify-center text-[13px] text-[var(--fg-muted)]">
                    Loading reports…
                  </div>
                }
              >
                <ReportsTab
                  sessions={sessions}
                  projects={projects}
                  settings={settings}
                />
              </Suspense>
            </motion.div>
          )}

          {activeTab === "settings" && (
            <motion.div
              key="settings"
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.12, ease: "easeOut" }}
              className="flex h-full w-full"
            >
              <SettingsTab
                settings={settings}
                syncState={syncState}
                cloudStatus={bootstrap?.cloudStatus ?? "disabled"}
                lanIp={bootstrap?.lanIp ?? "127.0.0.1"}
                deviceName={bootstrap?.deviceName ?? "Focus Desktop"}
                appVersion={bootstrap?.appVersion ?? "1.0.2"}
                onUpdateSettings={handleUpdateSettings}
                onApplyBootstrap={applyBootstrap}
              />
            </motion.div>
          )}
        </main>
      </div>
    </div>
  );
}
