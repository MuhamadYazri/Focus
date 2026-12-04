import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { LayoutGroup, motion } from "motion/react";
import {
  BarChart3,
  CheckSquare,
  Maximize2,
  Minus,
  Moon,
  Pause,
  PictureInPicture2,
  Play,
  Settings,
  Sun,
  Timer,
  X,
} from "lucide-react";
import { Toaster, toast } from "sonner";
import { ReportsTab } from "./components/ReportsTab";
import { SettingsTab } from "./components/SettingsTab";
import { TasksTab } from "./components/TasksTab";
import { TimerTab } from "./components/TimerTab";
import { playCompletionChime, syncSoundscapeAudio } from "./lib/audio";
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
  onWindowMorph,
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
  windowClose,
  windowMinimize,
  type WindowMorphPayload,
} from "./lib/tauri";
import { cn, rbSpringEasing } from "./lib/utils";
import type {
  BootstrapPayload,
  DesktopSettings,
  ProjectItem,
  SessionItem,
  SyncStateItem,
  TaskInput,
  TaskItem,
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
  const shellRef = useRef<HTMLDivElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const pillOverlayRef = useRef<HTMLDivElement>(null);
  const [timer, setTimer] = useState<TimerSnapshot>({
    mode: "work",
    timeLeft: 25 * 60,
    totalSecs: 25 * 60,
    isRunning: false,
    cycleCount: 1,
    activeTaskId: null,
    activeTaskTitle: null,
  });

  const runClipMorph = useCallback((payload: WindowMorphPayload) => {
    const el = shellRef.current;
    const contentEl = contentRef.current;
    const pillEl = pillOverlayRef.current;
    if (!el || typeof el.animate !== "function") return;

    [el, contentEl, pillEl].forEach((node) =>
      node?.getAnimations().forEach((a) => a.cancel()),
    );

    const pillClip = `inset(${payload.top}px ${payload.right}px ${payload.bottom}px ${payload.left}px round 22px)`;
    const fullClip = "inset(0px 0px 0px 0px round 0px)";

    if (payload.phase === "idle") {
      el.style.clipPath = "";
      el.style.willChange = "";
      if (contentEl) {
        contentEl.style.opacity = "";
        contentEl.style.willChange = "";
      }
      if (pillEl) pillEl.style.opacity = "0";
      return;
    }

    if (pillEl) {
      pillEl.style.left = `${payload.left}px`;
      pillEl.style.top = `${payload.top}px`;
    }

    if (payload.phase === "to-mini") {
      el.style.willChange = "clip-path";
      if (contentEl) contentEl.style.willChange = "opacity";
      el.animate([{ clipPath: fullClip }, { clipPath: pillClip }], {
        duration: 210,
        easing: "cubic-bezier(0.22, 1, 0.36, 1)",
        fill: "forwards",
      });
      contentEl?.animate([{ opacity: 1 }, { opacity: 0 }], {
        duration: 130,
        easing: "ease-out",
        fill: "forwards",
      });
      pillEl?.animate(
        [{ opacity: 0 }, { opacity: 1, offset: 0.5 }, { opacity: 1 }],
        {
          duration: 200,
          easing: "ease-out",
          fill: "forwards",
        },
      );
    } else if (payload.phase === "from-mini") {
      el.style.willChange = "clip-path";
      el.style.clipPath = pillClip;
      if (contentEl) {
        contentEl.style.willChange = "opacity";
        contentEl.style.opacity = "0";
      }
      if (pillEl) pillEl.style.opacity = "1";

      requestAnimationFrame(() => {
        el.style.clipPath = "";
        if (contentEl) contentEl.style.opacity = "";
        if (pillEl) pillEl.style.opacity = "0";

        const anim = el.animate(
          [{ clipPath: pillClip }, { clipPath: fullClip }],
          {
            duration: 460,
            easing: rbSpringEasing(),
          },
        );
        pillEl?.animate([{ opacity: 1 }, { opacity: 0 }], {
          duration: 140,
          easing: "ease-out",
        });
        contentEl?.animate(
          [{ opacity: 0 }, { opacity: 0, offset: 0.22 }, { opacity: 1 }],
          {
            duration: 380,
            easing: "ease-out",
          },
        );
        anim.onfinish = () => {
          el.style.clipPath = "";
          el.style.willChange = "";
          if (contentEl) {
            contentEl.style.opacity = "";
            contentEl.style.willChange = "";
          }
          if (pillEl) pillEl.style.opacity = "0";
        };
      });
    }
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
    let unlistenMorph: (() => void) | undefined;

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
    onWindowMorph((payload) => {
      runClipMorph(payload);
    }).then((fn) => {
      unlistenMorph = fn;
    });

    return () => {
      unlistenTimer?.();
      unlistenData?.();
      unlistenFinished?.();
      unlistenTheme?.();
      unlistenMini?.();
      unlistenMorph?.();
    };
  }, [refreshBootstrap, runClipMorph]);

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
      const result = await setMiniIslandVisible(next);
      setMiniVisible(result);
    } catch (err) {
      if (shellRef.current) {
        shellRef.current.getAnimations().forEach((a) => a.cancel());
        shellRef.current.style.clipPath = "";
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
    setBootstrap((prev) =>
      prev ? { ...prev, settings: nextSettings } : prev,
    );
  }, []);

  const handleSetSoundVolume = useCallback(async (v: number) => {
    if (!isTauriRuntime()) return;
    const nextSettings = await setSoundVolume(v);
    setBootstrap((prev) =>
      prev ? { ...prev, settings: nextSettings } : prev,
    );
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

  const handleToggleCompleted = useCallback(
    async (id: string) => {
      if (!isTauriRuntime()) return;
      applyBootstrap(await toggleTaskCompleted(id));
    },
    [applyBootstrap],
  );

  const handleDeleteTask = useCallback(
    async (id: string) => {
      if (!isTauriRuntime()) return;
      applyBootstrap(await deleteTask(id));
      toast.success("Task deleted");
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
      toast.success("Category removed");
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

  useEffect(() => {
    syncSoundscapeAudio(settings.soundscape, settings.soundVolume);
  }, [settings.soundscape, settings.soundVolume]);

  const morphMins = String(Math.floor(timer.timeLeft / 60)).padStart(2, "0");
  const morphSecs = String(timer.timeLeft % 60).padStart(2, "0");
  const morphLabel =
    (timer.activeTaskId
      ? tasks.find((t) => t.id === timer.activeTaskId && !t.isDeleted)?.title
      : undefined) ||
    (timer.mode === "short_break"
      ? "Short break"
      : timer.mode === "long_break"
        ? "Long break"
        : "Focus");
  const morphAccent = timer.isRunning
    ? timer.mode === "work"
      ? "#f97316"
      : "#10b981"
    : "var(--fg-muted)";
  const morphProgress =
    timer.totalSecs > 0
      ? Math.max(0, Math.min(1, 1 - timer.timeLeft / timer.totalSecs))
      : 0;
  const morphRingR = 14.5;
  const morphRingCirc = 2 * Math.PI * morphRingR;
  const morphRingOffset = morphRingCirc * (1 - morphProgress);

  return (
    <div
      ref={shellRef}
      className="relative flex h-full flex-col overflow-hidden bg-[var(--bg)] text-[var(--fg)]"
    >

      {/* Dynamic Island Pill Morph Overlay (border-transparent matches MiniIsland 1px border-box without drawing a double ring) */}
      <div
        ref={pillOverlayRef}
        style={{ opacity: 0 }}
        className="pointer-events-none absolute z-40 flex h-[44px] w-[260px] items-center justify-between gap-2.5 rounded-full border border-transparent pr-2 pl-3.5 text-[var(--fg)] select-none"
      >
        <div className="flex min-w-0 flex-1 items-center gap-2">
          <span
            className="h-2 w-2 shrink-0 rounded-full"
            style={{ backgroundColor: morphAccent }}
          />
          <div className="font-clash flex shrink-0 items-center text-[18px] leading-none font-semibold">
            <span className="inline-block w-[0.68em] text-center">
              {morphMins[0]}
            </span>
            <span className="inline-block w-[0.68em] text-center">
              {morphMins[1]}
            </span>
            <span className="inline-block w-[0.34em] text-center text-[15px] opacity-45">
              :
            </span>
            <span className="inline-block w-[0.68em] text-center">
              {morphSecs[0]}
            </span>
            <span className="inline-block w-[0.68em] text-center">
              {morphSecs[1]}
            </span>
          </div>
          <span className="h-3.5 w-px shrink-0 bg-[var(--border)]" />
          <span className="truncate text-[12px] font-medium text-[var(--fg-muted)]">
            {morphLabel}
          </span>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          <div className="relative flex h-8 w-8 items-center justify-center">
            <svg
              className="pointer-events-none absolute inset-0 -rotate-90"
              width="32"
              height="32"
              viewBox="0 0 32 32"
            >
              <circle
                cx="16"
                cy="16"
                r={morphRingR}
                fill="none"
                stroke="var(--border)"
                strokeWidth="1.75"
              />
              <circle
                cx="16"
                cy="16"
                r={morphRingR}
                fill="none"
                stroke={morphAccent}
                strokeWidth="1.75"
                strokeLinecap="round"
                strokeDasharray={morphRingCirc}
                strokeDashoffset={morphRingOffset}
              />
            </svg>
            <span className="relative z-10 flex h-6 w-6 items-center justify-center rounded-full bg-[var(--primary)] text-[var(--primary-fg)]">
              {timer.isRunning ? (
                <Pause className="h-3 w-3 fill-current" />
              ) : (
                <Play className="ml-0.5 h-3 w-3 fill-current" />
              )}
            </span>
          </div>
          <span className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--fg-muted)]">
            <Maximize2 className="h-3.5 w-3.5 stroke-[1.6]" />
          </span>
        </div>
      </div>

      <Toaster
        position="bottom-right"
        theme={isDark ? "dark" : "light"}
        richColors={false}
      />

      <div ref={contentRef} className="flex h-full min-h-0 w-full flex-col">
        {/* Frameless Custom Titlebar + Top Navigation Bar */}
        <header className="flex h-15 shrink-0 items-center justify-between border-b border-[var(--border)] px-5 select-none">
          <div className="flex items-center gap-2.5">
            <div className="h-2.5 w-2.5 rounded-full bg-[var(--accent-orange)]" />
            <span className="text-[16px] font-semibold tracking-tight">
              Focus
            </span>
          </div>

        <LayoutGroup id="top-nav">
          <nav className="relative isolate flex items-center gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
            {TABS.map((tab) => {
              const Icon = tab.icon;
              const active = activeTab === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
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
        </LayoutGroup>

        <div className="flex items-center gap-2">
          <motion.button
            type="button"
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
            className="flex h-full w-full will-change-[opacity,transform]"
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
            className="flex h-full w-full will-change-[opacity,transform]"
          >
            <TasksTab
              tasks={tasks}
              projects={projects}
              activeTaskId={timer.activeTaskId}
              onCreateTask={handleCreateTask}
              onUpdateTask={handleUpdateTask}
              onToggleCompleted={handleToggleCompleted}
              onToggleSubtask={handleToggleSubtask}
              onDeleteTask={handleDeleteTask}
              onStartTask={handleStartTask}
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
            className="flex h-full w-full will-change-[opacity,transform]"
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
            initial={{ opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.12, ease: "easeOut" }}
            className="flex h-full w-full will-change-[opacity,transform]"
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
