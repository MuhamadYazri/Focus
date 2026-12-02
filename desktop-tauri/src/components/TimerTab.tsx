import { useMemo, useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { AnimatePresence, motion } from "motion/react";
import {
  Check,
  ChevronDown,
  CloudRain,
  Headphones,
  ListChecks,
  Lock,
  LockOpen,
  Pause,
  Play,
  Search,
  Trees,
  Volume2,
  VolumeX,
  Waves,
  X,
} from "lucide-react";
import { cn } from "../lib/utils";
import {
  parseSubtasks,
  type DesktopSettings,
  type ProjectItem,
  type TaskItem,
  type TimerModeKey,
  type TimerSnapshot,
} from "../types";

const SPRING = { type: "spring" as const, stiffness: 460, damping: 34 };
const ROLL_SPRING = { type: "spring" as const, stiffness: 360, damping: 30 };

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

/** Single rolling digit with vertical filmstrip spring transition. */
function RollingSingleDigit({
  digit,
  className,
}: {
  digit: number;
  className?: string;
}) {
  return (
    <span className="relative inline-flex h-[1em] w-[0.68em] items-center justify-center overflow-visible">
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.span
          key={digit}
          initial={{ y: "-38%", opacity: 0 }}
          animate={{ y: "0%", opacity: 1 }}
          exit={{ y: "38%", opacity: 0 }}
          transition={ROLL_SPRING}
          className={cn("inline-block leading-none", className)}
        >
          {digit}
        </motion.span>
      </AnimatePresence>
    </span>
  );
}

/**
 * Exact mobile RollingTwoDigits signature:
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
        "text-[clamp(96px,15vh,138px)]",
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

/** Formats active task or mode into 1-2 monumental editorial lines matching mobile TimerScreen.kt. */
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

export function TimerTab({
  timer,
  settings,
  tasks,
  projects,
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
  const [soundOpen, setSoundOpen] = useState(false);
  const [subtasksOpen, setSubtasksOpen] = useState(false);
  const [taskQuery, setTaskQuery] = useState("");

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
      .filter((t) => !t.isDeleted && !t.completed)
      .filter((t) => (!q ? true : t.title.toLowerCase().includes(q)))
      .slice(0, 30);
  }, [tasks, taskQuery]);

  const mins = Math.floor(timer.timeLeft / 60);
  const secs = timer.timeLeft % 60;

  // Date & vertical cycle drum values (matching mobile TimerScreen.kt)
  const now = new Date();
  const dayShort = now.toLocaleDateString("en-US", { weekday: "short" }) + ",";
  const dateShort = now.toLocaleDateString("en-US", {
    day: "numeric",
    month: "short",
  });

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
  const durationLabel = activeTask?.durationMinutes
    ? `${activeTask.durationMinutes}m focus`
    : `${Math.max(1, Math.round(timer.totalSecs / 60))}m focus`;

  return (
    <div className="flex h-full min-h-0 w-full flex-col items-center justify-center py-4">
      <div className="my-auto flex h-full max-h-[680px] min-h-0 w-full max-w-[460px] flex-col justify-between gap-4">
        {/* 1. TOP UTILITY BAR: Circular Strict Mode & Soundscape on Left + Recessed Mode Pill on Right */}
        <div className="flex shrink-0 items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            {/* Strict Mode Circle Button */}
            <motion.button
              type="button"
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.92 }}
              onClick={onToggleStrictMode}
              title={
                settings.strictMode ? "Strict mode: On" : "Strict mode: Off"
              }
              aria-label="Toggle strict mode"
              className={cn(
                "flex h-10 w-10 items-center justify-center rounded-full border transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35",
                settings.strictMode
                  ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)] shadow-sm"
                  : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
              )}
            >
              {settings.strictMode ? (
                <Lock className="h-4 w-4 stroke-[1.6]" />
              ) : (
                <LockOpen className="h-4 w-4 stroke-[1.6]" />
              )}
            </motion.button>

            {/* Soundscape Popover Circle Button */}
            <Popover.Root open={soundOpen} onOpenChange={setSoundOpen}>
              <Popover.Trigger
                render={
                  <motion.button
                    type="button"
                    whileHover={{ scale: 1.05 }}
                    whileTap={{ scale: 0.92 }}
                    title="Ambient soundscape"
                    aria-label="Ambient soundscape"
                    className={cn(
                      "flex h-10 w-10 items-center justify-center rounded-full border transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35",
                      isSoundActive
                        ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)] shadow-sm"
                        : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                    )}
                  >
                    <Headphones className="h-4 w-4 stroke-[1.6]" />
                  </motion.button>
                }
              />
              <Popover.Portal>
                <Popover.Positioner sideOffset={8} align="start">
                  <Popover.Popup className="z-50 w-64 origin-top-left rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-3 text-[var(--fg)] shadow-xl outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
                    <div className="mb-2 text-[12px] font-medium text-[var(--fg-muted)]">
                      Ambient soundscape
                    </div>
                    <div className="grid grid-cols-2 gap-1.5">
                      {SOUNDSCAPES.map((s) => {
                        const Icon = s.icon;
                        const active = currentSound === s.id;
                        return (
                          <button
                            key={s.id}
                            type="button"
                            onClick={() => onSetSoundscape(s.id)}
                            className={cn(
                              "flex items-center gap-2 rounded-xl border px-2.5 py-2 text-[13px] font-medium transition-colors",
                              active
                                ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                                : "border-[var(--border)] bg-[var(--bg)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                            )}
                          >
                            <Icon className="h-3.5 w-3.5 stroke-[1.6]" />
                            <span>{s.label}</span>
                          </button>
                        );
                      })}
                    </div>
                    {isSoundActive && (
                      <div className="mt-3 flex items-center gap-2 border-t border-[var(--border)] pt-2.5">
                        <Volume2 className="h-4 w-4 shrink-0 stroke-[1.6] text-[var(--fg-muted)]" />
                        <input
                          type="range"
                          min={0}
                          max={100}
                          value={Math.round((settings.soundVolume ?? 0.6) * 100)}
                          onChange={(e) =>
                            onSetSoundVolume(Number(e.target.value) / 100)
                          }
                          className="h-1 w-full cursor-pointer accent-[var(--fg)]"
                        />
                        <span className="w-9 text-right text-[12px] tabular-nums text-[var(--fg-muted)]">
                          {Math.round((settings.soundVolume ?? 0.6) * 100)}%
                        </span>
                      </div>
                    )}
                  </Popover.Popup>
                </Popover.Positioner>
              </Popover.Portal>
            </Popover.Root>

            <AnimatePresence>
              {(settings.strictMode || isSoundActive) && (
                <motion.span
                  initial={{ opacity: 0, x: -4 }}
                  animate={{ opacity: 1, x: 0 }}
                  exit={{ opacity: 0, x: -4 }}
                  className="text-[12px] font-medium tabular-nums text-[var(--fg-muted)]"
                >
                  {[
                    settings.strictMode ? "Strict" : null,
                    isSoundActive
                      ? `${soundLabel} · ${Math.round((settings.soundVolume ?? 0.6) * 100)}%`
                      : null,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </motion.span>
              )}
            </AnimatePresence>
          </div>

          {/* Right: Recessed Pill Mode Switcher (Focus | Short | Long) */}
          <div className="relative flex items-center rounded-full border border-[var(--border)] bg-[var(--surface)] p-[3px]">
            {MODES.map((m) => {
              const selected = timer.mode === m.id;
              return (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => onModeChange(m.id)}
                  className={cn(
                    "relative z-10 min-w-[64px] rounded-full px-3 py-1.5 text-[13px] font-medium transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35",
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
        </div>

        {/* 2. HERO BLOCK: Tight Overlapping Stacked Clock + Date & Vertical Cycle Drum */}
        <div className="flex shrink-0 items-stretch gap-7">
          {/* Left: Stacked Filmstrip Clock hugging digits & hairlines */}
          <div className="flex w-fit flex-col">
            <div className="h-px w-full bg-[var(--border)]" />

            {/* Tier 1: Minutes (bottom ~30% cropped into middle hairline) */}
            <div className="relative flex h-[clamp(68px,10.8vh,96px)] items-start overflow-hidden pr-8 pt-0.5">
              <div className="-mt-[0.06em]">
                <OverlappedRollingDigits
                  value={mins}
                  colorClass="text-[var(--clock-min)]"
                />
              </div>
              <span className="absolute top-2.5 right-0 text-[12px] leading-normal font-medium text-[var(--clock-min)]">
                min
              </span>
            </div>

            <div className="h-px w-full bg-[var(--border)]" />

            {/* Tier 2: Seconds (full height) */}
            <div className="relative flex h-[clamp(92px,14.5vh,132px)] items-center overflow-hidden pr-8">
              <div className="-mt-[0.04em]">
                <OverlappedRollingDigits
                  value={secs}
                  colorClass="text-[var(--clock-sec)]"
                />
              </div>
              <span className="absolute top-3 right-0 text-[12px] leading-normal font-medium text-[var(--clock-sec)]">
                sec
              </span>
            </div>

            <div className="h-px w-full bg-[var(--border)]" />
          </div>

          {/* Right: Date at top + Vertical Pomodoro Cycle Drum at bottom */}
          <div className="flex flex-1 flex-col justify-between py-1">
            <div className="leading-snug">
              <div className="text-[14px] font-medium text-[var(--fg-muted)]">
                {dayShort}
              </div>
              <div className="text-[14px] font-semibold text-[var(--fg)]">
                {dateShort}
              </div>
            </div>

            <div className="tabular-nums flex flex-col items-start leading-none">
              <span className="text-[26px] font-medium tracking-tight text-[var(--fg)]/18">
                {pad2(prevCycle)}
              </span>
              <div className="my-0.5 flex items-baseline gap-1">
                <span className="text-[42px] font-semibold tracking-tight text-[var(--fg)]">
                  {pad2(currentCycle)}
                </span>
                <span className="text-[12px] font-medium text-[var(--fg-muted)]">
                  /{pad2(totalCycles)}
                </span>
              </div>
              <span className="text-[26px] font-medium tracking-tight text-[var(--fg)]/18">
                {pad2(nextCycle)}
              </span>
            </div>
          </div>
        </div>

        {/* 3. EDITORIAL TASK TITLE BLOCK (clickable task picker + optional subtasks popover) */}
        <div className="flex shrink-0 flex-col gap-1.5">
          <Popover.Root open={pickerOpen} onOpenChange={setPickerOpen}>
            <Popover.Trigger
              render={
                <button
                  type="button"
                  className="group flex w-full flex-col items-start rounded-xl text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/30"
                >
                  {editorialLines.map((line, idx) => (
                    <span
                      key={idx}
                      className="w-full truncate text-[clamp(28px,4.8vh,42px)] leading-[1.12] font-normal tracking-[-0.03em] text-[var(--fg)] transition-opacity group-hover:opacity-80"
                    >
                      {line}
                    </span>
                  ))}
                  <span className="mt-2 flex items-center gap-1.5 text-[13px] font-medium text-[var(--fg-muted)]">
                    {activeProject && (
                      <span
                        className="h-2 w-2 rounded-full"
                        style={{ backgroundColor: activeProject.color }}
                      />
                    )}
                    <span>
                      {activeProject ? `${activeProject.name} · ` : ""}
                      {activeTask
                        ? `Click to change task · ${durationLabel}`
                        : `Click to choose task · ${durationLabel}`}
                    </span>
                    <ChevronDown
                      className={cn(
                        "h-4 w-4 stroke-[1.6] transition-transform duration-150",
                        pickerOpen && "rotate-180",
                      )}
                    />
                  </span>
                </button>
              }
            />

            <Popover.Portal>
              <Popover.Positioner sideOffset={8} align="start">
                <Popover.Popup className="z-50 w-[340px] origin-top-left rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-2.5 shadow-xl outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
                  <div className="mb-2 flex items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3 py-2">
                    <Search className="h-4 w-4 shrink-0 stroke-[1.6] text-[var(--fg-muted)]" />
                    <input
                      value={taskQuery}
                      onChange={(e) => setTaskQuery(e.target.value)}
                      placeholder="Filter active tasks..."
                      className="w-full bg-transparent text-[14px] text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:outline-none"
                      autoFocus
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
                              setTaskQuery("");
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

          {/* Compact Subtasks Pill Popover (keeps main canvas clean & viewport-fitted!) */}
          <AnimatePresence>
            {activeTask && activeSubtasks.length > 0 && (
              <motion.div
                initial={{ opacity: 0, y: 4 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -4 }}
                className="pt-1"
              >
                <Popover.Root
                  open={subtasksOpen}
                  onOpenChange={setSubtasksOpen}
                >
                  <Popover.Trigger
                    render={
                      <button
                        type="button"
                        className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5 text-[12px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35"
                      >
                        <ListChecks className="h-3.5 w-3.5 stroke-[1.6]" />
                        <span className="tabular-nums">
                          Subtasks{" "}
                          {activeSubtasks.filter((s) => s.completed).length}/
                          {activeSubtasks.length}
                        </span>
                      </button>
                    }
                  />
                  <Popover.Portal>
                    <Popover.Positioner sideOffset={6} align="start">
                      <Popover.Popup className="z-50 w-72 origin-top-left rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-2.5 shadow-xl outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
                        <div className="max-h-44 space-y-1 overflow-y-auto">
                          {activeSubtasks.map((sub) => (
                            <button
                              key={sub.id}
                              type="button"
                              onClick={() =>
                                onToggleSubtask(activeTask.id, sub.id)
                              }
                              className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-[13px] hover:bg-[var(--bg)]"
                            >
                              <span
                                className={cn(
                                  "flex h-4 w-4 shrink-0 items-center justify-center rounded-[5px] border transition-colors",
                                  sub.completed
                                    ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                                    : "border-[var(--border)] bg-[var(--bg)]",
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
                      </Popover.Popup>
                    </Popover.Positioner>
                  </Popover.Portal>
                </Popover.Root>
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        {/* 4. BOTTOM TRANSPORT CONTROLS: Restart | 64px Play Circle | Skip */}
        <div className="flex shrink-0 flex-col items-center gap-3 pb-1">
          <div className="flex items-center justify-center gap-10">
            <motion.button
              type="button"
              whileTap={{ scale: 0.94 }}
              onClick={onRestart}
              className="rounded-lg px-2.5 py-2 text-[14px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35"
            >
              Restart
            </motion.button>

            <motion.button
              type="button"
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.92 }}
              onClick={onTogglePlay}
              aria-label={timer.isRunning ? "Pause" : "Start Focus"}
              className="flex h-16 w-16 items-center justify-center rounded-full bg-[var(--primary)] text-[var(--primary-fg)] shadow-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/45 focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg)]"
            >
              {timer.isRunning ? (
                <Pause className="h-6 w-6 fill-current" />
              ) : (
                <Play className="ml-0.5 h-6 w-6 fill-current" />
              )}
            </motion.button>

            <motion.button
              type="button"
              whileTap={{ scale: 0.94 }}
              onClick={onSkip}
              className="rounded-lg px-2.5 py-2 text-[14px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35"
            >
              Skip
            </motion.button>
          </div>

          <div className="text-[12px] text-[var(--fg-muted)]">
            Space Start / Pause · R Restart · Ctrl+M Mini Island
          </div>
        </div>
      </div>
    </div>
  );
}
