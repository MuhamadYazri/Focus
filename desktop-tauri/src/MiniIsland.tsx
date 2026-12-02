import { useEffect, useState } from "react";
import NumberFlow, { NumberFlowGroup } from "@number-flow/react";
import { motion } from "motion/react";
import { Maximize2, Pause, Play } from "lucide-react";
import {
  focusMainWindow,
  getBootstrap,
  onThemeChanged,
  onTimerState,
  setMiniIslandVisible,
  timerToggle,
} from "./lib/tauri";
import type { TimerSnapshot } from "./types";

export function MiniIsland() {
  const [timer, setTimer] = useState<TimerSnapshot>({
    mode: "work",
    timeLeft: 25 * 60,
    totalSecs: 25 * 60,
    isRunning: false,
    cycleCount: 1,
  });
  const [isDark, setIsDark] = useState(true);

  useEffect(() => {
    document.body.classList.add("mini-window");
    let unlistenTimer: (() => void) | undefined;
    let unlistenTheme: (() => void) | undefined;

    getBootstrap().then((data) => {
      setTimer(data.timer);
      setIsDark(data.settings.isDarkTheme);
    });

    onTimerState((snap) => setTimer(snap)).then((fn) => {
      unlistenTimer = fn;
    });
    onThemeChanged((dark) => setIsDark(dark)).then((fn) => {
      unlistenTheme = fn;
    });

    return () => {
      unlistenTimer?.();
      unlistenTheme?.();
    };
  }, []);

  const mins = Math.floor(timer.timeLeft / 60);
  const secs = timer.timeLeft % 60;
  const dotColor = timer.isRunning
    ? timer.mode === "work"
      ? "bg-[#f97316]"
      : "bg-[#10b981]"
    : "bg-neutral-500";

  return (
    <div className={isDark ? "dark h-full w-full p-1" : "h-full w-full p-1"}>
      <div
        data-tauri-drag-region
        className="flex h-full w-full cursor-grab items-center justify-between gap-2 rounded-full border border-[var(--border)] bg-[var(--surface)]/95 px-3.5 text-[var(--fg)] shadow-lg backdrop-blur-md active:cursor-grabbing"
      >
        <div
          data-tauri-drag-region
          className="flex items-center gap-2.5 select-none"
        >
          <motion.span
            animate={{
              scale: timer.isRunning ? [1, 1.25, 1] : 1,
              opacity: timer.isRunning ? [0.85, 1, 0.85] : 0.55,
            }}
            transition={{
              duration: 2,
              repeat: timer.isRunning ? Infinity : 0,
              ease: "easeInOut",
            }}
            className={`h-2 w-2 rounded-full ${dotColor}`}
          />
          <NumberFlowGroup>
            <div
              data-tauri-drag-region
              className="tabular-nums flex items-baseline text-[18px] font-semibold tracking-tight"
            >
              <NumberFlow
                value={mins}
                format={{ minimumIntegerDigits: 2 }}
                trend={-1}
              />
              <span className="mx-0.5 opacity-60">:</span>
              <NumberFlow
                value={secs}
                format={{ minimumIntegerDigits: 2 }}
                trend={-1}
              />
            </div>
          </NumberFlowGroup>
        </div>

        <div className="flex items-center gap-1">
          <motion.button
            whileHover={{ scale: 1.06 }}
            whileTap={{ scale: 0.92 }}
            onClick={() => timerToggle().then(setTimer)}
            aria-label={timer.isRunning ? "Pause" : "Start"}
            className="flex h-7 w-7 items-center justify-center rounded-full bg-[var(--primary)] text-[var(--primary-fg)] transition-colors"
          >
            {timer.isRunning ? (
              <Pause className="h-3.5 w-3.5 fill-current" />
            ) : (
              <Play className="ml-0.5 h-3.5 w-3.5 fill-current" />
            )}
          </motion.button>
          <motion.button
            whileHover={{ scale: 1.06 }}
            whileTap={{ scale: 0.92 }}
            onClick={async () => {
              await setMiniIslandVisible(false);
              await focusMainWindow();
            }}
            aria-label="Expand Focus"
            className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]"
          >
            <Maximize2 className="h-3.5 w-3.5" />
          </motion.button>
        </div>
      </div>
    </div>
  );
}
