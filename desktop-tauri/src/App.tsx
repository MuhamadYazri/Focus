import { useEffect, useState } from "react";
import NumberFlow, { NumberFlowGroup } from "@number-flow/react";
import { AnimatePresence, motion } from "motion/react";
import {
  BarChart3,
  CheckSquare,
  Moon,
  Pause,
  PictureInPicture2,
  Play,
  RotateCcw,
  Settings,
  SkipForward,
  Sun,
  Timer,
} from "lucide-react";
import { Toaster, toast } from "sonner";
import {
  getBootstrap,
  isTauriRuntime,
  onMiniVisibilityChanged,
  onThemeChanged,
  onTimerState,
  setDarkTheme,
  setMiniIslandVisible,
  timerRestart,
  timerSetMode,
  timerSkip,
  timerToggle,
  type BootstrapPayload,
  type TimerModeKey,
  type TimerSnapshot,
} from "./lib/tauri";
import { cn } from "./lib/utils";

type TabId = "timer" | "tasks" | "reports" | "settings";

const TABS: { id: TabId; label: string; icon: typeof Timer }[] = [
  { id: "timer", label: "Timer", icon: Timer },
  { id: "tasks", label: "Tasks", icon: CheckSquare },
  { id: "reports", label: "Reports", icon: BarChart3 },
  { id: "settings", label: "Settings", icon: Settings },
];

const MODES: { id: TimerModeKey; label: string }[] = [
  { id: "work", label: "Focus" },
  { id: "short_break", label: "Short Break" },
  { id: "long_break", label: "Long Break" },
];

const SPRING = { type: "spring" as const, stiffness: 460, damping: 34 };

export function App() {
  const [activeTab, setActiveTab] = useState<TabId>("timer");
  const [isDark, setIsDark] = useState(true);
  const [miniVisible, setMiniVisible] = useState(false);
  const [bootstrap, setBootstrap] = useState<BootstrapPayload | null>(null);
  const [timer, setTimer] = useState<TimerSnapshot>({
    mode: "work",
    timeLeft: 25 * 60,
    totalSecs: 25 * 60,
    isRunning: false,
    cycleCount: 1,
  });

  useEffect(() => {
    document.body.classList.add("main-window");
    let unlistenTimer: (() => void) | undefined;
    let unlistenTheme: (() => void) | undefined;
    let unlistenMini: (() => void) | undefined;

    getBootstrap().then((data) => {
      setBootstrap(data);
      setTimer(data.timer);
      setIsDark(data.settings.is_dark_theme);
      setMiniVisible(data.miniVisible);
    });

    onTimerState((snap) => setTimer(snap)).then((fn) => {
      unlistenTimer = fn;
    });
    onThemeChanged((dark) => setIsDark(dark)).then((fn) => {
      unlistenTheme = fn;
    });
    onMiniVisibilityChanged((vis) => setMiniVisible(vis)).then((fn) => {
      unlistenMini = fn;
    });

    return () => {
      unlistenTimer?.();
      unlistenTheme?.();
      unlistenMini?.();
    };
  }, []);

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

  const handleTogglePlay = async () => {
    if (!isTauriRuntime()) {
      setTimer((t) => ({ ...t, isRunning: !t.isRunning }));
      return;
    }
    setTimer(await timerToggle());
  };

  const handleRestart = async () => {
    if (!isTauriRuntime()) {
      setTimer((t) => ({ ...t, isRunning: false, timeLeft: t.totalSecs }));
      return;
    }
    setTimer(await timerRestart());
  };

  const handleSkip = async () => {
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
  };

  const handleModeChange = async (mode: TimerModeKey) => {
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
  };

  const handleToggleTheme = async () => {
    const next = !isDark;
    setIsDark(next);
    await setDarkTheme(next);
  };

  const handleToggleMini = async () => {
    const next = !miniVisible;
    try {
      const result = await setMiniIslandVisible(next);
      setMiniVisible(result);
      if (result) {
        toast.success("Mini Island active (always on top)");
      }
    } catch (err) {
      toast.error(String(err));
    }
  };

  const mins = Math.floor(timer.timeLeft / 60);
  const secs = timer.timeLeft % 60;
  const progress =
    timer.totalSecs > 0
      ? Math.min(1, Math.max(0, 1 - timer.timeLeft / timer.totalSecs))
      : 0;

  return (
    <div className="flex h-full flex-col bg-[var(--bg)] text-[var(--fg)]">
      <Toaster
        position="bottom-right"
        theme={isDark ? "dark" : "light"}
        richColors={false}
      />

      {/* Top Navigation Bar */}
      <header className="flex items-center justify-between border-b border-[var(--border)] px-6 py-3.5">
        <div className="flex items-center gap-2.5">
          <div className="h-2.5 w-2.5 rounded-full bg-[var(--accent-orange)]" />
          <span className="text-sm font-semibold tracking-tight">Focus</span>
          <span className="rounded-md border border-[var(--border)] bg-[var(--surface)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--fg-muted)]">
            Tauri Spike
          </span>
        </div>

        {/* Spring-animated segmented navigation */}
        <nav className="relative flex items-center gap-0.5 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
          {TABS.map((tab) => {
            const Icon = tab.icon;
            const active = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                onClick={() => setActiveTab(tab.id)}
                className={cn(
                  "relative z-10 flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors duration-150",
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
                <Icon className="h-3.5 w-3.5" />
                <span>{tab.label}</span>
              </button>
            );
          })}
        </nav>

        {/* Right Controls: Mini Island & Theme */}
        <div className="flex items-center gap-1.5">
          <motion.button
            whileHover={{ scale: 1.03 }}
            whileTap={{ scale: 0.95 }}
            onClick={handleToggleMini}
            className={cn(
              "flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition-colors",
              miniVisible
                ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
            )}
          >
            <PictureInPicture2 className="h-3.5 w-3.5" />
            <span>Mini</span>
          </motion.button>

          <motion.button
            whileHover={{ scale: 1.05 }}
            whileTap={{ scale: 0.92 }}
            onClick={handleToggleTheme}
            aria-label="Toggle theme"
            className="flex h-8 w-8 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)]"
          >
            {isDark ? (
              <Sun className="h-3.5 w-3.5" />
            ) : (
              <Moon className="h-3.5 w-3.5" />
            )}
          </motion.button>
        </div>
      </header>

      {/* Tab Content with directional presence transition */}
      <main className="relative flex flex-1 items-center justify-center overflow-hidden p-8">
        <AnimatePresence mode="wait">
          {activeTab === "timer" ? (
            <motion.section
              key="timer"
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -10 }}
              transition={{ duration: 0.18, ease: "easeOut" }}
              className="flex w-full max-w-md flex-col items-center gap-8"
            >
              {/* Mode Segmented Control */}
              <div className="relative flex items-center gap-1 rounded-full border border-[var(--border)] bg-[var(--surface)] p-1">
                {MODES.map((m) => {
                  const selected = timer.mode === m.id;
                  return (
                    <button
                      key={m.id}
                      onClick={() => handleModeChange(m.id)}
                      className={cn(
                        "relative z-10 rounded-full px-4 py-1.5 text-xs font-medium transition-colors duration-150",
                        selected
                          ? "text-[var(--primary-fg)]"
                          : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                      )}
                    >
                      {selected && (
                        <motion.span
                          layoutId="timer-mode-pill"
                          transition={SPRING}
                          className="absolute inset-0 -z-10 rounded-full bg-[var(--primary)]"
                        />
                      )}
                      {m.label}
                    </button>
                  );
                })}
              </div>

              {/* Rolling Apple-style Countdown */}
              <div className="flex flex-col items-center gap-3">
                <NumberFlowGroup>
                  <div className="tabular-nums flex items-baseline text-[104px] leading-none font-semibold tracking-tighter">
                    <NumberFlow
                      value={mins}
                      format={{ minimumIntegerDigits: 2 }}
                      trend={-1}
                    />
                    <span className="mx-1 opacity-40">:</span>
                    <NumberFlow
                      value={secs}
                      format={{ minimumIntegerDigits: 2 }}
                      trend={-1}
                    />
                  </div>
                </NumberFlowGroup>

                {/* Hairline Progress Track */}
                <div className="h-1 w-64 overflow-hidden rounded-full bg-[var(--surface-elevated)]">
                  <motion.div
                    className="h-full rounded-full bg-[var(--fg)]"
                    animate={{ width: `${progress * 100}%` }}
                    transition={{ duration: 0.35, ease: "easeOut" }}
                  />
                </div>

                <p className="text-xs text-[var(--fg-muted)]">
                  {timer.activeTaskTitle
                    ? timer.activeTaskTitle
                    : `Session #${timer.cycleCount} · focus-core connected`}
                </p>
              </div>

              {/* Tactile Controls */}
              <div className="flex items-center gap-3">
                <motion.button
                  whileHover={{ scale: 1.05 }}
                  whileTap={{ scale: 0.92 }}
                  onClick={handleRestart}
                  aria-label="Reset timer"
                  className="flex h-11 w-11 items-center justify-center rounded-2xl border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]"
                >
                  <RotateCcw className="h-4 w-4" />
                </motion.button>

                <motion.button
                  whileHover={{ scale: 1.03 }}
                  whileTap={{ scale: 0.95 }}
                  onClick={handleTogglePlay}
                  className="flex h-12 min-w-36 items-center justify-center gap-2 rounded-2xl bg-[var(--primary)] px-7 text-sm font-semibold text-[var(--primary-fg)] shadow-sm transition-opacity"
                >
                  {timer.isRunning ? (
                    <>
                      <Pause className="h-4 w-4 fill-current" />
                      <span>Pause</span>
                    </>
                  ) : (
                    <>
                      <Play className="h-4 w-4 fill-current" />
                      <span>Start Focus</span>
                    </>
                  )}
                </motion.button>

                <motion.button
                  whileHover={{ scale: 1.05 }}
                  whileTap={{ scale: 0.92 }}
                  onClick={handleSkip}
                  aria-label="Skip phase"
                  className="flex h-11 w-11 items-center justify-center rounded-2xl border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]"
                >
                  <SkipForward className="h-4 w-4" />
                </motion.button>
              </div>
            </motion.section>
          ) : (
            <motion.section
              key={activeTab}
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -10 }}
              transition={{ duration: 0.18, ease: "easeOut" }}
              className="flex w-full max-w-lg flex-col items-center gap-3 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-8 text-center"
            >
              <h2 className="text-base font-semibold capitalize">
                {activeTab} — Phase 2
              </h2>
              <p className="text-xs leading-relaxed text-[var(--fg-muted)]">
                Connected to shared <code>focus-core</code> storage:{" "}
                <strong>{bootstrap?.tasks.length ?? 0}</strong> tasks,{" "}
                <strong>{bootstrap?.projects.length ?? 0}</strong> categories,{" "}
                <strong>{bootstrap?.sessions.length ?? 0}</strong> sessions
                loaded from disk.
              </p>
            </motion.section>
          )}
        </AnimatePresence>
      </main>
    </div>
  );
}
