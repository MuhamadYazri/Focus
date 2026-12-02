import { useCallback, useEffect, useRef, useState } from "react";
import { motion } from "motion/react";
import { Maximize2, Pause, Play } from "lucide-react";
import {
  focusMainWindow,
  getBootstrap,
  onMiniVisibilityChanged,
  onThemeChanged,
  onTimerState,
  setMiniIslandVisible,
  timerToggle,
} from "./lib/tauri";
import type { TaskItem, TimerSnapshot } from "./types";

const MODE_LABELS: Record<string, string> = {
  work: "Focus",
  short_break: "Short break",
  long_break: "Long break",
};

const IDLE_MS = 5000;

export function MiniIsland() {
  const [timer, setTimer] = useState<TimerSnapshot>({
    mode: "work",
    timeLeft: 25 * 60,
    totalSecs: 25 * 60,
    isRunning: false,
    cycleCount: 1,
  });
  const [tasks, setTasks] = useState<TaskItem[]>([]);
  const [isDark, setIsDark] = useState(true);
  const [isHovered, setIsHovered] = useState(false);
  const [isIdle, setIsIdle] = useState(false);
  const [morphPhase, setMorphPhase] = useState<"in" | "visible" | "out">("in");

  const idleTimerRef = useRef<number | null>(null);

  const scheduleIdle = useCallback(() => {
    if (idleTimerRef.current !== null) {
      window.clearTimeout(idleTimerRef.current);
    }
    setIsIdle(false);
    idleTimerRef.current = window.setTimeout(() => {
      setIsIdle(true);
    }, IDLE_MS);
  }, []);

  const clearIdle = useCallback(() => {
    if (idleTimerRef.current !== null) {
      window.clearTimeout(idleTimerRef.current);
      idleTimerRef.current = null;
    }
    setIsIdle(false);
  }, []);

  useEffect(() => {
    if (isHovered) {
      clearIdle();
    } else if (morphPhase === "visible") {
      scheduleIdle();
    }
  }, [isHovered, morphPhase, clearIdle, scheduleIdle]);

  useEffect(() => {
    document.body.classList.add("mini-window");
    let unlistenTimer: (() => void) | undefined;
    let unlistenTheme: (() => void) | undefined;
    let unlistenMini: (() => void) | undefined;

    getBootstrap().then((data) => {
      setTimer(data.timer);
      setTasks(data.tasks);
      setIsDark(data.settings.isDarkTheme);
    });

    onTimerState((snap) => setTimer(snap)).then((fn) => {
      unlistenTimer = fn;
    });
    onThemeChanged((dark) => setIsDark(dark)).then((fn) => {
      unlistenTheme = fn;
    });
    onMiniVisibilityChanged((visible) => {
      if (visible) {
        setMorphPhase("in");
        setIsIdle(false);
        requestAnimationFrame(() => {
          setMorphPhase("visible");
          scheduleIdle();
        });
      }
    }).then((fn) => {
      unlistenMini = fn;
    });

    // Initial enter morph on mount
    const raf = requestAnimationFrame(() => {
      setMorphPhase("visible");
      scheduleIdle();
    });

    return () => {
      cancelAnimationFrame(raf);
      clearIdle();
      unlistenTimer?.();
      unlistenTheme?.();
      unlistenMini?.();
    };
  }, [scheduleIdle, clearIdle]);

  const handleExpandToFull = async () => {
    if (morphPhase === "out") return;
    clearIdle();
    setMorphPhase("out");
    await new Promise((r) => window.setTimeout(r, 150));
    await setMiniIslandVisible(false);
    await focusMainWindow();
  };

  const mins = String(Math.floor(timer.timeLeft / 60)).padStart(2, "0");
  const secs = String(timer.timeLeft % 60).padStart(2, "0");
  const progress =
    timer.totalSecs > 0
      ? Math.max(0, Math.min(1, 1 - timer.timeLeft / timer.totalSecs))
      : 0;

  const activeTaskTitle = timer.activeTaskId
    ? tasks.find((t) => t.id === timer.activeTaskId && !t.isDeleted)?.title
    : undefined;
  const subLabel = activeTaskTitle || MODE_LABELS[timer.mode] || "Focus";

  const accentHex = timer.isRunning
    ? timer.mode === "work"
      ? "#f97316"
      : "#10b981"
    : "var(--fg-muted)";

  const ringR = 14.5;
  const ringCirc = 2 * Math.PI * ringR;
  const ringOffset = ringCirc * (1 - progress);

  const targetOpacity =
    morphPhase === "in"
      ? 0
      : morphPhase === "out"
        ? 0
        : isIdle && !isHovered
          ? 0.42
          : 1;
  const targetScale =
    morphPhase === "in" ? 0.86 : morphPhase === "out" ? 1.14 : 1;

  return (
    <div
      className={
        isDark ? "dark h-full w-full p-[18px]" : "h-full w-full p-[18px]"
      }
    >
      <motion.div
        data-tauri-drag-region
        onMouseEnter={() => setIsHovered(true)}
        onMouseLeave={() => setIsHovered(false)}
        onPointerDown={() => {
          setIsHovered(true);
          clearIdle();
        }}
        onDoubleClick={handleExpandToFull}
        animate={{
          opacity: targetOpacity,
          scale: targetScale,
          y: morphPhase === "in" ? -6 : 0,
        }}
        transition={{
          opacity: {
            duration:
              morphPhase === "out"
                ? 0.14
                : isIdle && !isHovered
                  ? 0.55
                  : 0.18,
            ease: "easeOut",
          },
          scale:
            morphPhase === "out"
              ? { duration: 0.14, ease: [0.22, 1, 0.36, 1] }
              : { type: "spring", stiffness: 460, damping: 32 },
          y: { type: "spring", stiffness: 460, damping: 32 },
        }}
        className="flex h-full w-full cursor-grab items-center justify-between gap-2.5 rounded-full border border-[var(--border)] bg-[var(--surface)]/95 pr-2 pl-3.5 text-[var(--fg)] shadow-[0_4px_10px_rgba(0,0,0,0.10)] backdrop-blur-md active:cursor-grabbing dark:shadow-[0_4px_12px_rgba(0,0,0,0.45)]"
      >
        {/* Left: Status dot + static-width Clash Display countdown + subtle context label */}
        <div
          data-tauri-drag-region
          className="flex min-w-0 flex-1 items-center gap-2 select-none"
        >
          <span
            className="h-2 w-2 shrink-0 rounded-full transition-colors duration-200"
            style={{ backgroundColor: accentHex }}
          />
          <div
            data-tauri-drag-region
            className="font-clash flex shrink-0 items-center text-[18px] leading-none font-semibold"
          >
            <span className="inline-block w-[0.68em] text-center">
              {mins[0]}
            </span>
            <span className="inline-block w-[0.68em] text-center">
              {mins[1]}
            </span>
            <span className="inline-block w-[0.34em] text-center text-[15px] opacity-45">
              :
            </span>
            <span className="inline-block w-[0.68em] text-center">
              {secs[0]}
            </span>
            <span className="inline-block w-[0.68em] text-center">
              {secs[1]}
            </span>
          </div>
          <span className="h-3.5 w-px shrink-0 bg-[var(--border)]" />
          <span
            data-tauri-drag-region
            className="truncate text-[12px] font-medium text-[var(--fg-muted)]"
          >
            {subLabel}
          </span>
        </div>

        {/* Right: Play/Pause with SVG progress ring + Expand */}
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
                r={ringR}
                fill="none"
                stroke="var(--border)"
                strokeWidth="1.75"
              />
              <circle
                cx="16"
                cy="16"
                r={ringR}
                fill="none"
                stroke={accentHex}
                strokeWidth="1.75"
                strokeLinecap="round"
                strokeDasharray={ringCirc}
                strokeDashoffset={ringOffset}
                className="transition-[stroke-dashoffset] duration-300"
              />
            </svg>
            <motion.button
              type="button"
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.92 }}
              onClick={() => {
                scheduleIdle();
                timerToggle().then(setTimer);
              }}
              aria-label={timer.isRunning ? "Pause" : "Start"}
              className="relative z-10 flex h-6 w-6 items-center justify-center rounded-full bg-[var(--primary)] text-[var(--primary-fg)] transition-colors focus-visible:outline-none"
            >
              {timer.isRunning ? (
                <Pause className="h-3 w-3 fill-current" />
              ) : (
                <Play className="ml-0.5 h-3 w-3 fill-current" />
              )}
            </motion.button>
          </div>

          <motion.button
            type="button"
            whileHover={{ scale: 1.06 }}
            whileTap={{ scale: 0.92 }}
            onClick={handleExpandToFull}
            aria-label="Expand Focus"
            className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)] focus-visible:outline-none"
          >
            <Maximize2 className="h-3.5 w-3.5 stroke-[1.6]" />
          </motion.button>
        </div>
      </motion.div>
    </div>
  );
}
