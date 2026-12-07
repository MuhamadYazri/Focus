import { memo, useEffect, useMemo, useRef, useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { AnimatePresence, LayoutGroup, motion } from "motion/react";
import {
  Check,
  CloudRain,
  Lock,
  LockOpen,
  Pause,
  Play,
  RotateCcw,
  Search,
  SkipForward,
  Trees,
  Volume2,
  VolumeX,
  Waves,
  X,
} from "lucide-react";
import { syncSoundscapeAudio } from "../lib/audio";
import { cn } from "../lib/utils";
import {
  classifyTaskSchedule,
  getTodayIso,
  parseSubtasks,
  type DesktopSettings,
  type ProjectItem,
  type SessionItem,
  type TaskItem,
  type TimerModeKey,
  type TimerSnapshot,
} from "../types";

const SPRING = { type: "spring" as const, stiffness: 460, damping: 34 };
const ROLL_SPRING = { type: "spring" as const, stiffness: 360, damping: 30 };
const WEEKDAY_FMT = new Intl.DateTimeFormat("en-US", { weekday: "short" });
const DATE_FMT = new Intl.DateTimeFormat("en-US", {
  day: "numeric",
  month: "short",
});

const MODES: { id: TimerModeKey; label: string }[] = [
  { id: "work", label: "Focus" },
  { id: "short_break", label: "Short" },
  { id: "long_break", label: "Long" },
];

const SOUNDSCAPES = [
  { id: "none", label: "Silent", icon: VolumeX },
  { id: "forest", label: "Forest", icon: Trees },
  { id: "rain", label: "Rain", icon: CloudRain },
  { id: "waves", label: "Waves", icon: Waves },
];

interface TimerTabProps {
  timer: TimerSnapshot;
  settings: DesktopSettings;
  tasks: TaskItem[];
  projects: ProjectItem[];
  sessions: SessionItem[];
  onTogglePlay: () => void;
  onRestart: () => void;
  onSkip: () => void;
  onModeChange: (mode: TimerModeKey) => void;
  onSelectTask: (taskId: string | null) => void;
  onToggleSubtask: (taskId: string, subtaskId: string) => void;
  onSetSoundscape: (soundscape: string) => void;
  onSetSoundVolume: (volume: number) => void;
  onToggleStrictMode: () => void;
}

function formatHoursMinutes(totalMins: number): string {
  const mins = Math.max(0, Math.round(totalMins));
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  if (h === 0) return `${m}m`;
  if (m === 0) return `${h}h`;
  return `${h}h ${m}m`;
}

/** Single rolling digit with zero-layout GPU filmstrip spring transition. */
const RollingSingleDigit = memo(function RollingSingleDigit({
  digit,
  className,
}: {
  digit: number;
  className?: string;
}) {
  return (
    <span className="relative inline-flex h-[1em] w-[0.68em] items-center justify-center overflow-visible">
      <AnimatePresence mode="sync" initial={false}>
        <motion.span
          key={digit}
          initial={{ y: "-38%", opacity: 0 }}
          animate={{ y: "0%", opacity: 1 }}
          exit={{ y: "38%", opacity: 0 }}
          transition={ROLL_SPRING}
          className={cn(
            "absolute inset-0 flex items-center justify-center leading-none transform-gpu will-change-[transform,opacity]",
            className,
          )}
        >
          {digit}
        </motion.span>
      </AnimatePresence>
    </span>
  );
});

/**
 * Exact mobile RollingTwoDigits signature scaled for monumental desktop presence:
 * - Tens digit sits in front (z-10) with an 8px outside canvas-bg knockout stroke
 * - Ones digit sits behind (z-0), tucked left by negative margin so tens carves cleanly into ones
 */
function OverlappedRollingDigits({
  value,
  colorClass,
}: {
  value: number;
  colorClass: string;
}) {
  const clamped = Math.max(0, Math.min(99, value));
  const tens = Math.floor(clamped / 10);
  const ones = clamped % 10;

  return (
    <div
      className={cn(
        "font-clash tabular-nums relative inline-flex items-start font-bold leading-none select-none",
        "text-[clamp(114px,19vh,218px)]",
        colorClass,
      )}
    >
      <span className="relative z-10 inline-flex">
        <RollingSingleDigit digit={tens} className="digit-knockout-stroke" />
      </span>
      <span className="relative z-0 -ml-[0.17em] inline-flex">
        <RollingSingleDigit digit={ones} />
      </span>
    </div>
  );
}

/** Formats active task or mode into 1-2 monumental editorial lines. */
function formatEditorialLines(
  activeTask: TaskItem | null,
  mode: TimerModeKey,
): string[] {
  if (activeTask && activeTask.title.trim()) {
    const words = activeTask.title.trim().split(/\s+/);
    if (words.length <= 2) return [words.join(" ")];
    if (words.length === 3) return [`${words[0]} ${words[1]}`, words[2]];
    const mid = Math.ceil(words.length / 2);
    return [words.slice(0, mid).join(" "), words.slice(mid).join(" ")];
  }
  if (mode === "short_break") return ["Short", "Break"];
  if (mode === "long_break") return ["Long", "Break"];
  return ["Focus", "Session"];
}

export const TimerTab = memo(function TimerTab({
  timer,
  settings,
  tasks,
  projects,
  sessions,
  onTogglePlay,
  onRestart,
  onSkip,
  onModeChange,
  onSelectTask,
  onToggleSubtask,
  onSetSoundscape,
  onSetSoundVolume,
  onToggleStrictMode,
}: TimerTabProps) {
  const [pickerOpen, setPickerOpen] = useState(false);
  const [taskQuery, setTaskQuery] = useState("");
  const searchInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!pickerOpen) return;
    const id = requestAnimationFrame(() => {
      searchInputRef.current?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(id);
  }, [pickerOpen]);

  const todayIso = getTodayIso();

  const activeTask = useMemo(
    () =>
      timer.activeTaskId
        ? tasks.find((t) => t.id === timer.activeTaskId && !t.isDeleted) ?? null
        : null,
    [tasks, timer.activeTaskId],
  );

  const activeSubtasks = useMemo(
    () => (activeTask ? parseSubtasks(activeTask.subtasksJson) : []),
    [activeTask],
  );

  const projectMap = useMemo(() => {
    const map = new Map<string, ProjectItem>();
    for (const p of projects) {
      if (!p.isDeleted) map.set(p.id, p);
    }
    return map;
  }, [projects]);

  const activeProject = activeTask?.projectId
    ? projectMap.get(activeTask.projectId)
    : undefined;

  const candidateTasks = useMemo(() => {
    const q = taskQuery.trim().toLowerCase();
    return tasks
      .filter((t) => !t.isDeleted && !t.completed && (t.estimatedPomos || 0) > 0)
      .filter((t) => (!q ? true : t.title.toLowerCase().includes(q)))
      .slice(0, 30);
  }, [tasks, taskQuery]);

  // Up Next queue: today's incomplete Focus tasks first, then remaining incomplete Focus tasks
  const { upNextTasks, todayQueueCount } = useMemo(() => {
    const incomplete = tasks.filter(
      (t) =>
        !t.isDeleted &&
        !t.completed &&
        (t.estimatedPomos || 0) > 0 &&
        t.id !== timer.activeTaskId,
    );
    const inToday = incomplete.filter(
      (t) => classifyTaskSchedule(t, todayIso).inToday,
    );
    const others = incomplete.filter(
      (t) => !classifyTaskSchedule(t, todayIso).inToday,
    );
    const ordered = [...inToday, ...others];
    return {
      upNextTasks: ordered.slice(0, 3),
      todayQueueCount: inToday.length,
    };
  }, [tasks, timer.activeTaskId, todayIso]);

  // Daily Goal progress (live from today's completed focus sessions)
  const todayMins = useMemo(
    () =>
      sessions
        .filter((s) => s.dateStr === todayIso)
        .reduce((acc, s) => acc + s.duration, 0),
    [sessions, todayIso],
  );
  const dailyGoalMins = Math.max(30, Math.round(settings.dailyGoalHours * 60));
  const dailyGoalPct = Math.min(
    100,
    Math.round((todayMins / dailyGoalMins) * 100),
  );

  const mins = Math.floor(timer.timeLeft / 60);
  const secs = timer.timeLeft % 60;

  // Date & vertical cycle drum values (memoized per day so 1Hz ticks don't reformat)
  const { dayShort, dateShort } = useMemo(() => {
    const now = new Date();
    return {
      dayShort: WEEKDAY_FMT.format(now) + ",",
      dateShort: DATE_FMT.format(now),
    };
  }, [todayIso]);

  const totalCycles = activeTask
    ? Math.max(1, activeTask.estimatedPomos)
    : Math.max(1, settings.longBreakInterval || 4);
  const currentCycle = activeTask
    ? activeTask.completedPomos
    : ((timer.cycleCount - 1) % totalCycles) + 1;
  const prevCycle = activeTask
    ? currentCycle > 0
      ? currentCycle - 1
      : totalCycles
    : currentCycle > 1
      ? currentCycle - 1
      : totalCycles;
  const nextCycle = activeTask
    ? currentCycle < totalCycles
      ? currentCycle + 1
      : 0
    : currentCycle < totalCycles
      ? currentCycle + 1
      : 1;

  const pad2 = (n: number) => String(Math.max(0, n)).padStart(2, "0");

  const editorialLines = useMemo(
    () => formatEditorialLines(activeTask, timer.mode),
    [activeTask, timer.mode],
  );

  const currentSound = settings.soundscape || "none";
  const isSoundActive = currentSound !== "none";
  const soundLabel =
    SOUNDSCAPES.find((s) => s.id === currentSound)?.label ?? "Silent";
  const [localVolume, setLocalVolume] = useState(settings.soundVolume ?? 0.6);
  useEffect(() => {
    setLocalVolume(settings.soundVolume ?? 0.6);
  }, [settings.soundVolume]);
  const soundVolPct = Math.round(localVolume * 100);

  const completedSubtaskCount = activeSubtasks.filter((s) => s.completed).length;

  return (
    <div className="flex h-full min-h-0 w-full overflow-y-auto pr-1 [contain:layout_paint]">
      <div className="mx-auto my-auto grid w-full max-w-[980px] grid-cols-1 items-center gap-6 py-1 lg:grid-cols-[minmax(0,480px)_390px] lg:justify-center lg:gap-10 xl:grid-cols-[minmax(0,520px)_400px] xl:gap-12">
        {/* LEFT HERO STAGE: Monumental Desktop Focus Studio */}
        <div className="flex min-w-0 flex-col justify-between gap-5 xl:gap-7">
          {/* 1. Top Control Strip: Mode Pill + Strict Switch adjacent */}
          <div className="flex flex-wrap items-center justify-start gap-3">
            <LayoutGroup id="timer-mode">
              <div className="relative isolate flex items-center rounded-full border border-[var(--border)] bg-[var(--surface)] p-1">
                {MODES.map((m) => {
                  const selected = timer.mode === m.id;
                  return (
                    <button
                      key={m.id}
                      type="button"
                      onClick={() => onModeChange(m.id)}
                      className={cn(
                        "relative z-10 min-w-[70px] rounded-full px-3.5 py-1.5 text-[13px] font-medium transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35",
                        selected
                          ? "text-[var(--primary-fg)]"
                          : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                      )}
                    >
                      {selected && (
                        <motion.span
                          layoutId="timer-mode-pill"
                          transition={SPRING}
                          className="absolute inset-0 -z-10 rounded-full bg-[var(--primary)] shadow-xs"
                        />
                      )}
                      {m.label}
                    </button>
                  );
                })}
              </div>
            </LayoutGroup>

            <motion.button
              type="button"
              whileTap={{ scale: 0.97 }}
              onClick={onToggleStrictMode}
              role="switch"
              aria-checked={settings.strictMode}
              className={cn(
                "group inline-flex h-10 items-center gap-2.5 rounded-full border pl-3.5 pr-2 text-[13px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35",
                settings.strictMode
                  ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)] shadow-xs"
                  : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:border-[var(--fg)]/25 hover:text-[var(--fg)]",
              )}
            >
              {settings.strictMode ? (
                <Lock className="h-3.5 w-3.5 stroke-[1.8]" />
              ) : (
                <LockOpen className="h-3.5 w-3.5 stroke-[1.7]" />
              )}
              <span>Strict mode</span>
              <span
                className={cn(
                  "relative inline-flex h-5 w-9 shrink-0 items-center rounded-full p-0.5 transition-colors",
                  settings.strictMode
                    ? "bg-[var(--primary-fg)]/20"
                    : "bg-[var(--surface-elevated)]",
                )}
              >
                <motion.span
                  initial={false}
                  animate={{ x: settings.strictMode ? 16 : 0 }}
                  transition={SPRING}
                  className={cn(
                    "h-4 w-4 rounded-full shadow-xs will-change-transform",
                    settings.strictMode
                      ? "bg-[var(--primary-fg)]"
                      : "bg-[var(--fg-muted)]/60 group-hover:bg-[var(--fg)]/75",
                  )}
                />
              </span>
            </motion.button>
          </div>

          {/* 2. Hero Block: Larger Stacked Filmstrip Clock + Date & Vertical Cycle Drum */}
          <div className="flex shrink-0 items-stretch gap-8 sm:gap-12">
            {/* Stacked Filmstrip Clock hugging digits & hairlines */}
            <div className="flex w-fit flex-col">
              <div className="h-px w-full bg-[var(--border)]" />

              {/* Tier 1: Minutes (bottom ~30% cropped into middle hairline) */}
              <div className="relative flex h-[clamp(80px,13.6vh,154px)] items-start overflow-hidden pr-10 pt-1">
                <div className="-mt-[0.06em]">
                  <OverlappedRollingDigits
                    value={mins}
                    colorClass="text-[var(--clock-min)]"
                  />
                </div>
                <span className="absolute top-2.5 right-0 text-[12px] leading-none font-medium text-[var(--clock-min)]">
                  min
                </span>
              </div>

              <div className="h-px w-full bg-[var(--border)]" />

              {/* Tier 2: Seconds (full height) */}
              <div className="relative flex h-[clamp(114px,19vh,220px)] items-center overflow-hidden pr-10 pt-1">
                <div className="-mt-[0.04em]">
                  <OverlappedRollingDigits
                    value={secs}
                    colorClass="text-[var(--clock-sec)]"
                  />
                </div>
                <span className="absolute top-3 right-0 text-[12px] leading-none font-medium text-[var(--clock-sec)]">
                  sec
                </span>
              </div>

              <div className="h-px w-full bg-[var(--border)]" />
            </div>

            {/* Right of Clock: Larger Date at top + Vertical Pomodoro Cycle Drum at bottom */}
            <div className="flex flex-1 flex-col justify-between py-2">
              <div className="leading-snug">
                <div className="text-[15px] font-medium text-[var(--fg-muted)] xl:text-[17px]">
                  {dayShort}
                </div>
                <div className="text-[17px] font-semibold text-[var(--fg)] xl:text-[20px]">
                  {dateShort}
                </div>
              </div>

              <div className="tabular-nums flex flex-col items-start leading-none">
                <span className="text-[28px] font-medium tracking-tight text-[var(--fg)]/18 xl:text-[34px]">
                  {pad2(prevCycle)}
                </span>
                <div className="my-1 flex items-baseline gap-2">
                  <span className="text-[48px] font-semibold tracking-tight text-[var(--fg)] xl:text-[60px]">
                    {pad2(currentCycle)}
                  </span>
                  <span className="text-[14px] font-medium text-[var(--fg-muted)] xl:text-[16px]">
                    /{pad2(totalCycles)}
                  </span>
                </div>
                <span className="text-[28px] font-medium tracking-tight text-[var(--fg)]/18 xl:text-[34px]">
                  {pad2(nextCycle)}
                </span>
              </div>
            </div>
          </div>

          {/* 3. Clean Editorial Task Title Block (project dot only, zero redundant duration/pomo text) */}
          <div className="flex flex-col gap-1.5">
            {editorialLines.map((line, idx) => (
              <span
                key={idx}
                className="w-full truncate text-[clamp(28px,4vh,44px)] leading-[1.1] font-medium tracking-[-0.03em] text-[var(--fg)]"
              >
                {line}
              </span>
            ))}
            {activeProject && (
              <div className="mt-0.5 flex items-center gap-2 text-[13px] font-medium text-[var(--fg-muted)]">
                <span
                  className="h-2 w-2 rounded-full"
                  style={{ backgroundColor: activeProject.color }}
                />
                <span>{activeProject.name}</span>
              </div>
            )}
          </div>

          {/* 4. Minimalist Transport Controls */}
          <div className="flex flex-col items-start gap-3">
            <div className="flex items-center gap-2">
              <motion.button
                type="button"
                whileHover={{ scale: 1.015 }}
                whileTap={{ scale: 0.96 }}
                onClick={onTogglePlay}
                aria-label={timer.isRunning ? "Pause" : "Start Focus"}
                className="inline-flex h-11 min-w-[144px] items-center justify-center gap-2 rounded-full bg-[var(--primary)] px-5 text-[14px] font-medium text-[var(--primary-fg)] transition-opacity hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/45"
              >
                {timer.isRunning ? (
                  <>
                    <Pause className="h-3.5 w-3.5 fill-current" />
                    <span>Pause</span>
                  </>
                ) : (
                  <>
                    <Play className="h-3.5 w-3.5 fill-current" />
                    <span>
                      {timer.mode === "work" ? "Start Focus" : "Start Break"}
                    </span>
                  </>
                )}
              </motion.button>

              <motion.button
                type="button"
                whileTap={{ scale: 0.94 }}
                onClick={onRestart}
                title="Restart (R)"
                aria-label="Restart"
                className="inline-flex h-10 w-10 items-center justify-center rounded-full text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface)] hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35"
              >
                <RotateCcw className="h-4 w-4 stroke-[1.75]" />
              </motion.button>

              <motion.button
                type="button"
                whileTap={{ scale: 0.94 }}
                onClick={onSkip}
                title="Skip"
                aria-label="Skip"
                className="inline-flex h-10 w-10 items-center justify-center rounded-full text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface)] hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35"
              >
                <SkipForward className="h-4 w-4 stroke-[1.75]" />
              </motion.button>
            </div>

            <div className="flex flex-wrap items-center gap-3 pl-1 text-[12px] text-[var(--fg-muted)]">
              <span className="inline-flex items-center gap-1.5">
                <kbd className="rounded-md border border-[var(--border)] bg-[var(--surface)] px-1.5 py-0.5 font-sans text-[11px] font-medium text-[var(--fg)]">
                  Space
                </kbd>
                <span>Play / Pause</span>
              </span>
              <span className="inline-flex items-center gap-1.5">
                <kbd className="rounded-md border border-[var(--border)] bg-[var(--surface)] px-1.5 py-0.5 font-sans text-[11px] font-medium text-[var(--fg)]">
                  R
                </kbd>
                <span>Restart</span>
              </span>
              <span className="inline-flex items-center gap-1.5">
                <kbd className="rounded-md border border-[var(--border)] bg-[var(--surface)] px-1.5 py-0.5 font-sans text-[11px] font-medium text-[var(--fg)]">
                  Ctrl+M
                </kbd>
                <span>Mini</span>
              </span>
            </div>
          </div>
        </div>

        {/* RIGHT COMPANION RAIL: Standalone Daily Goal, Merged Focus Queue (Active + Up Next), Ambient Soundscape */}
        <aside className="flex flex-col gap-3.5">
          {/* Card 1: Standalone Daily Goal */}
          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4 xl:p-5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[13px] font-medium text-[var(--fg-muted)]">
                Daily goal
              </span>
              <span className="inline-flex h-6 items-center rounded-md bg-[var(--surface-elevated)] px-2 text-[12px] font-semibold tabular-nums text-[var(--fg)]">
                {dailyGoalPct}%
              </span>
            </div>

            <div className="mt-2 flex items-baseline gap-1.5 tabular-nums">
              <span className="text-[30px] leading-none font-semibold tracking-tight text-[var(--fg)] xl:text-[32px]">
                {formatHoursMinutes(todayMins)}
              </span>
              <span className="text-[14px] font-normal text-[var(--fg-muted)]">
                / {settings.dailyGoalHours}h
              </span>
            </div>

            <div className="mt-3 h-2 w-full overflow-hidden rounded-full bg-[var(--surface-elevated)]">
              <div
                className="h-full w-full origin-left rounded-full bg-[var(--fg)] transition-transform duration-300 will-change-transform"
                style={{ transform: `scaleX(${dailyGoalPct / 100})` }}
              />
            </div>
          </div>

          {/* Card 2: Merged Focus Queue (Pinned Active Task + Inline Subtasks + Up Next) */}
          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4 xl:p-5">
            <div className="mb-3 flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <span className="text-[15px] font-semibold text-[var(--fg)]">
                  Focus queue
                </span>
                <span className="rounded-md bg-[var(--surface-elevated)] px-1.5 py-0.5 text-[11px] font-medium tabular-nums text-[var(--fg-muted)]">
                  Today · {todayQueueCount + (activeTask ? 1 : 0)}
                </span>
              </div>

              <Popover.Root
                open={pickerOpen}
                onOpenChange={(open) => {
                  setPickerOpen(open);
                  if (open) setTaskQuery("");
                }}
              >
                <Popover.Trigger
                  render={
                    <button
                      type="button"
                      className="h-7 rounded-lg border border-[var(--border)] bg-[var(--bg)] px-2.5 text-[12px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35"
                    >
                      {activeTask ? "Switch" : "Pick task"}
                    </button>
                  }
                />
                <Popover.Portal>
                  <Popover.Positioner sideOffset={8} align="end">
                    <Popover.Popup className="z-50 w-[340px] origin-top-right transform-gpu rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-2.5 shadow-md outline-none will-change-[transform,opacity] [contain:layout_paint] transition-[opacity,transform] duration-100 ease-out data-[starting-style]:-translate-y-1 data-[starting-style]:opacity-0 data-[ending-style]:-translate-y-1 data-[ending-style]:opacity-0">
                      <div className="mb-2 flex items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3 py-2">
                        <Search className="h-4 w-4 shrink-0 stroke-[1.6] text-[var(--fg-muted)]" />
                        <input
                          ref={searchInputRef}
                          value={taskQuery}
                          onChange={(e) => setTaskQuery(e.target.value)}
                          placeholder="Filter active tasks..."
                          className="w-full bg-transparent text-[14px] text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:outline-none"
                        />
                        {taskQuery && (
                          <button
                            type="button"
                            aria-label="Clear filter"
                            onClick={() => setTaskQuery("")}
                            className="text-[var(--fg-muted)] hover:text-[var(--fg)]"
                          >
                            <X className="h-3.5 w-3.5" />
                          </button>
                        )}
                      </div>

                      <div className="max-h-56 space-y-0.5 overflow-y-auto pr-0.5">
                        <button
                          type="button"
                          onClick={() => {
                            onSelectTask(null);
                            setPickerOpen(false);
                          }}
                          className={cn(
                            "flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-[13px] transition-colors",
                            !activeTask
                              ? "bg-[var(--surface-elevated)] font-medium text-[var(--fg)]"
                              : "text-[var(--fg-muted)] hover:bg-[var(--bg)] hover:text-[var(--fg)]",
                          )}
                        >
                          <span>No task (free focus)</span>
                          {!activeTask && <Check className="h-3.5 w-3.5" />}
                        </button>

                        {candidateTasks.length === 0 ? (
                          <div className="py-6 text-center text-[13px] text-[var(--fg-muted)]">
                            No matching tasks
                          </div>
                        ) : (
                          candidateTasks.map((t) => {
                            const selected = t.id === activeTask?.id;
                            const proj = t.projectId
                              ? projectMap.get(t.projectId)
                              : undefined;
                            return (
                              <button
                                key={t.id}
                                type="button"
                                onClick={() => {
                                  onSelectTask(t.id);
                                  setPickerOpen(false);
                                }}
                                className={cn(
                                  "flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-[13px] transition-colors",
                                  selected
                                    ? "bg-[var(--surface-elevated)] font-medium text-[var(--fg)]"
                                    : "text-[var(--fg)] hover:bg-[var(--bg)]",
                                )}
                              >
                                <div className="flex min-w-0 items-center gap-2">
                                  {proj && (
                                    <span
                                      className="h-2 w-2 shrink-0 rounded-full"
                                      style={{ backgroundColor: proj.color }}
                                    />
                                  )}
                                  <span className="truncate">{t.title}</span>
                                </div>
                                <span className="shrink-0 tabular-nums text-[12px] text-[var(--fg-muted)]">
                                  {t.completedPomos}/{t.estimatedPomos}
                                </span>
                              </button>
                            );
                          })
                        )}
                      </div>
                    </Popover.Popup>
                  </Popover.Positioner>
                </Popover.Portal>
              </Popover.Root>
            </div>

            {/* Pinned Active Focus Row (merged from old Card 1) */}
            {activeTask && (
              <div className="mb-3 rounded-xl border border-[var(--fg)]/18 bg-[var(--bg)] p-3">
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span
                        className="h-2 w-2 shrink-0 rounded-full"
                        style={{
                          backgroundColor: timer.isRunning
                            ? timer.mode === "work"
                              ? "#f97316"
                              : "#10b981"
                            : activeProject?.color ?? "var(--fg)",
                        }}
                      />
                      <span className="truncate text-[14px] font-semibold text-[var(--fg)]">
                        {activeTask.title}
                      </span>
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-1.5 pl-4 text-[12px] tabular-nums text-[var(--fg-muted)]">
                      {activeProject && <span>{activeProject.name} ·</span>}
                      <span>
                        {activeTask.completedPomos}/{activeTask.estimatedPomos}{" "}
                        pomos
                      </span>
                      {activeSubtasks.length > 0 && (
                        <span>
                          · {completedSubtaskCount}/{activeSubtasks.length}{" "}
                          subtasks
                        </span>
                      )}
                    </div>
                  </div>
                  <button
                    type="button"
                    aria-label="Clear active task"
                    title="Clear active task"
                    onClick={() => onSelectTask(null)}
                    className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>

                {activeSubtasks.length > 0 && (
                  <div className="mt-2.5 max-h-28 space-y-1 overflow-y-auto border-t border-[var(--border)] pt-2 pr-0.5">
                    {activeSubtasks.map((sub) => (
                      <button
                        key={sub.id}
                        type="button"
                        onClick={() => onToggleSubtask(activeTask.id, sub.id)}
                        className="flex w-full items-center gap-2 rounded-lg px-1.5 py-1 text-left text-[12.5px] transition-colors hover:bg-[var(--surface)]"
                      >
                        <span
                          className={cn(
                            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[5px] border transition-colors",
                            sub.completed
                              ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                              : "border-[var(--border)] bg-[var(--surface)]",
                          )}
                        >
                          {sub.completed && (
                            <Check className="h-2.5 w-2.5 stroke-[2.5]" />
                          )}
                        </span>
                        <span
                          className={cn(
                            "truncate",
                            sub.completed
                              ? "text-[var(--fg-muted)] line-through opacity-70"
                              : "text-[var(--fg)]",
                          )}
                        >
                          {sub.title}
                        </span>
                      </button>
                    ))}
                  </div>
                )}
              </div>
            )}

            {/* Up Next Queue Rows */}
            {upNextTasks.length === 0 ? (
              <div className="rounded-xl border border-dashed border-[var(--border)] py-4 text-center text-[13px] text-[var(--fg-muted)]">
                {activeTask
                  ? "No more queued tasks"
                  : "All queued tasks are done"}
              </div>
            ) : (
              <div className="space-y-1.5">
                {activeTask && (
                  <div className="pb-0.5 text-[11.5px] font-medium text-[var(--fg-muted)]">
                    Up next
                  </div>
                )}
                {upNextTasks.map((t) => {
                  const proj = t.projectId
                    ? projectMap.get(t.projectId)
                    : undefined;
                  return (
                    <button
                      key={t.id}
                      type="button"
                      onClick={() => onSelectTask(t.id)}
                      className="group flex w-full items-center justify-between gap-3 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3 py-2 text-left transition-colors hover:border-[var(--fg)]/30"
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        <span
                          className="h-2 w-2 shrink-0 rounded-full"
                          style={{
                            backgroundColor: proj?.color ?? "var(--fg-muted)",
                          }}
                        />
                        <div className="min-w-0">
                          <div className="truncate text-[13px] font-medium leading-tight text-[var(--fg)]">
                            {t.title}
                          </div>
                          <div className="mt-0.5 text-[12px] leading-tight tabular-nums text-[var(--fg-muted)]">
                            {proj ? `${proj.name} · ` : ""}
                            {t.completedPomos}/{t.estimatedPomos} pomos
                          </div>
                        </div>
                      </div>
                      <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors group-hover:border-[var(--primary)] group-hover:bg-[var(--primary)] group-hover:text-[var(--primary-fg)]">
                        <Play className="ml-0.5 h-3 w-3 fill-current" />
                      </span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          {/* Card 3: Ambient Soundscape & Inline Volume */}
          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4 xl:p-5">
            <div className="mb-2.5 flex items-center justify-between gap-2">
              <span className="text-[13px] font-medium text-[var(--fg-muted)]">
                Ambient soundscape
              </span>
              <span className="text-[12px] tabular-nums text-[var(--fg-muted)]">
                {isSoundActive ? `${soundLabel} · ${soundVolPct}%` : "Silent"}
              </span>
            </div>

            <div className="grid grid-cols-4 gap-1.5">
              {SOUNDSCAPES.map((s) => {
                const active = currentSound === s.id;
                return (
                  <button
                    key={s.id}
                    type="button"
                    onClick={() => onSetSoundscape(s.id)}
                    className={cn(
                      "h-8 rounded-xl border text-[13px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35 xl:h-9",
                      active
                        ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                        : "border-[var(--border)] bg-[var(--bg)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                    )}
                  >
                    {s.label}
                  </button>
                );
              })}
            </div>

            <div
              className={cn(
                "mt-3 flex items-center gap-2.5 transition-opacity",
                !isSoundActive && "opacity-40",
              )}
            >
              <Volume2 className="h-4 w-4 shrink-0 stroke-[1.6] text-[var(--fg-muted)]" />
              <input
                type="range"
                min={0}
                max={100}
                disabled={!isSoundActive}
                value={soundVolPct}
                onChange={(e) => {
                  const nextVol = Number(e.target.value) / 100;
                  setLocalVolume(nextVol);
                  syncSoundscapeAudio(currentSound, nextVol);
                }}
                onPointerUp={() => onSetSoundVolume(localVolume)}
                onKeyUp={() => onSetSoundVolume(localVolume)}
                onBlur={() => onSetSoundVolume(localVolume)}
                aria-label="Soundscape volume"
                className="h-1 w-full cursor-pointer accent-[var(--fg)] disabled:cursor-not-allowed"
              />
              <span className="w-9 text-right text-[12px] tabular-nums text-[var(--fg-muted)]">
                {soundVolPct}%
              </span>
            </div>
          </div>
        </aside>
      </div>
    </div>
  );
});
