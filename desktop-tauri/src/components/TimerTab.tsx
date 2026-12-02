import { useMemo, useState } from "react";
import { Popover } from "@base-ui/react/popover";
import NumberFlow, { NumberFlowGroup } from "@number-flow/react";
import { AnimatePresence, motion } from "motion/react";
import {
  Check,
  ChevronDown,
  CloudRain,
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

const MODES: { id: TimerModeKey; label: string }[] = [
  { id: "work", label: "Focus" },
  { id: "short_break", label: "Short Break" },
  { id: "long_break", label: "Long Break" },
];

const SOUNDSCAPES = [
  { id: "none", label: "Off", icon: VolumeX },
  { id: "rain", label: "Rain", icon: CloudRain },
  { id: "forest", label: "Forest", icon: Trees },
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
}: TimerTabProps) {
  const [pickerOpen, setPickerOpen] = useState(false);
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

  const candidateTasks = useMemo(() => {
    const q = taskQuery.trim().toLowerCase();
    return tasks
      .filter((t) => !t.isDeleted && !t.completed)
      .filter((t) => (!q ? true : t.title.toLowerCase().includes(q)))
      .slice(0, 30);
  }, [tasks, taskQuery]);

  const mins = Math.floor(timer.timeLeft / 60);
  const secs = timer.timeLeft % 60;
  const progress =
    timer.totalSecs > 0
      ? Math.min(1, Math.max(0, 1 - timer.timeLeft / timer.totalSecs))
      : 0;

  return (
    <div className="flex h-full w-full flex-col items-center justify-between py-4">
      {/* Top: Mode Segmented Control + Active Task Selector */}
      <div className="flex flex-col items-center gap-4">
        <div className="relative flex items-center gap-1 rounded-full border border-[var(--border)] bg-[var(--surface)] p-1">
          {MODES.map((m) => {
            const selected = timer.mode === m.id;
            return (
              <button
                key={m.id}
                onClick={() => onModeChange(m.id)}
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

        {/* Active Task Combobox Popover (Base UI) */}
        <Popover.Root open={pickerOpen} onOpenChange={setPickerOpen}>
          <div className="flex items-center gap-1.5">
            <Popover.Trigger
              className={cn(
                "flex max-w-[320px] items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3.5 py-2 text-xs font-medium transition-colors hover:bg-[var(--surface-elevated)] active:scale-[0.98]",
                activeTask ? "text-[var(--fg)]" : "text-[var(--fg-muted)]",
              )}
            >
              {activeTask?.projectId && projectMap.get(activeTask.projectId) && (
                <span
                  className="h-2 w-2 shrink-0 rounded-full"
                  style={{
                    backgroundColor: projectMap.get(activeTask.projectId)?.color,
                  }}
                />
              )}
              <span className="truncate">
                {activeTask
                  ? activeTask.title
                  : "Select a task to focus on..."}
              </span>
              <ChevronDown
                className={cn(
                  "h-3.5 w-3.5 shrink-0 text-[var(--fg-muted)] transition-transform duration-200",
                  pickerOpen && "rotate-180",
                )}
              />
            </Popover.Trigger>

            <AnimatePresence>
              {activeTask && (
                <motion.button
                  initial={{ opacity: 0, scale: 0.85, width: 0 }}
                  animate={{ opacity: 1, scale: 1, width: 30 }}
                  exit={{ opacity: 0, scale: 0.85, width: 0 }}
                  transition={{ duration: 0.16 }}
                  onClick={() => onSelectTask(null)}
                  aria-label="Clear active task"
                  className="flex h-[32px] items-center justify-center overflow-hidden rounded-xl border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]"
                >
                  <X className="h-3.5 w-3.5 shrink-0" />
                </motion.button>
              )}
            </AnimatePresence>
          </div>

          <Popover.Portal>
            <Popover.Positioner sideOffset={8} align="center">
              <Popover.Popup className="z-50 w-[320px] origin-top rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-2 shadow-xl outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
                <div className="mb-2 flex items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5">
                  <Search className="h-3.5 w-3.5 text-[var(--fg-muted)]" />
                  <input
                    value={taskQuery}
                    onChange={(e) => setTaskQuery(e.target.value)}
                    placeholder="Filter active tasks..."
                    className="w-full bg-transparent text-xs text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:outline-none"
                    autoFocus
                  />
                  {taskQuery && (
                    <button
                      onClick={() => setTaskQuery("")}
                      className="text-[var(--fg-muted)] hover:text-[var(--fg)]"
                    >
                      <X className="h-3 w-3" />
                    </button>
                  )}
                </div>

                <div className="max-h-56 space-y-0.5 overflow-y-auto pr-0.5">
                  <button
                    onClick={() => {
                      onSelectTask(null);
                      setPickerOpen(false);
                    }}
                    className={cn(
                      "flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-xs transition-colors",
                      !activeTask
                        ? "bg-[var(--surface-elevated)] font-medium text-[var(--fg)]"
                        : "text-[var(--fg-muted)] hover:bg-[var(--surface)] hover:text-[var(--fg)]",
                    )}
                  >
                    <span>No task (free focus)</span>
                    {!activeTask && <Check className="h-3.5 w-3.5" />}
                  </button>

                  {candidateTasks.length === 0 ? (
                    <div className="py-6 text-center text-xs text-[var(--fg-muted)]">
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
                          onClick={() => {
                            onSelectTask(t.id);
                            setPickerOpen(false);
                            setTaskQuery("");
                          }}
                          className={cn(
                            "flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-xs transition-colors",
                            selected
                              ? "bg-[var(--surface-elevated)] font-medium text-[var(--fg)]"
                              : "text-[var(--fg)] hover:bg-[var(--surface)]",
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
                          <span className="shrink-0 text-[10px] tabular-nums text-[var(--fg-muted)]">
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

      {/* Center: Rolling Clock + Controls + Inline Active Subtasks */}
      <div className="flex w-full max-w-md flex-col items-center gap-6">
        <div className="flex flex-col items-center gap-3">
          <NumberFlowGroup>
            <div className="tabular-nums flex items-baseline text-[112px] leading-none font-semibold tracking-tighter">
              <NumberFlow
                value={mins}
                format={{ minimumIntegerDigits: 2 }}
                trend={-1}
              />
              <span className="mx-1 opacity-35">:</span>
              <NumberFlow
                value={secs}
                format={{ minimumIntegerDigits: 2 }}
                trend={-1}
              />
            </div>
          </NumberFlowGroup>

          <div className="h-1 w-64 overflow-hidden rounded-full bg-[var(--surface-elevated)]">
            <motion.div
              className="h-full rounded-full bg-[var(--fg)]"
              animate={{ width: `${progress * 100}%` }}
              transition={{ duration: 0.35, ease: "easeOut" }}
            />
          </div>

          <p className="text-xs text-[var(--fg-muted)]">
            Session #{timer.cycleCount}
            {activeTask
              ? ` · ${activeTask.completedPomos}/${activeTask.estimatedPomos} pomos`
              : ""}
          </p>
        </div>

        <div className="flex items-center gap-3">
          <motion.button
            whileHover={{ scale: 1.05 }}
            whileTap={{ scale: 0.92 }}
            onClick={onRestart}
            title="Reset (R)"
            aria-label="Reset timer"
            className="flex h-11 w-11 items-center justify-center rounded-2xl border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]"
          >
            <RotateCcw className="h-4 w-4" />
          </motion.button>

          <motion.button
            whileHover={{ scale: 1.03 }}
            whileTap={{ scale: 0.95 }}
            onClick={onTogglePlay}
            className="flex h-12 min-w-40 items-center justify-center gap-2 rounded-2xl bg-[var(--primary)] px-7 text-sm font-semibold text-[var(--primary-fg)] shadow-sm transition-opacity"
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
            onClick={onSkip}
            title="Skip phase"
            aria-label="Skip phase"
            className="flex h-11 w-11 items-center justify-center rounded-2xl border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]"
          >
            <SkipForward className="h-4 w-4" />
          </motion.button>
        </div>

        {/* Inline Active Task Subtasks */}
        <AnimatePresence>
          {activeTask && activeSubtasks.length > 0 && (
            <motion.div
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              transition={{ duration: 0.18 }}
              className="w-full max-w-sm rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-3"
            >
              <div className="mb-2 flex items-center justify-between px-1 text-[11px] font-medium text-[var(--fg-muted)]">
                <span>Subtasks</span>
                <span className="tabular-nums">
                  {activeSubtasks.filter((s) => s.completed).length}/
                  {activeSubtasks.length}
                </span>
              </div>
              <div className="max-h-32 space-y-1 overflow-y-auto">
                {activeSubtasks.map((sub) => (
                  <button
                    key={sub.id}
                    onClick={() => onToggleSubtask(activeTask.id, sub.id)}
                    className="flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left text-xs transition-colors hover:bg-[var(--surface-elevated)] active:scale-[0.99]"
                  >
                    <span
                      className={cn(
                        "flex h-4 w-4 shrink-0 items-center justify-center rounded-[5px] border transition-colors",
                        sub.completed
                          ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                          : "border-[var(--border)] bg-[var(--bg)]",
                      )}
                    >
                      {sub.completed && <Check className="h-3 w-3 stroke-[2.5]" />}
                    </span>
                    <span
                      className={cn(
                        "truncate transition-opacity",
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
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      {/* Bottom: Ambient Soundscape Bar + Volume */}
      <div className="flex flex-wrap items-center justify-center gap-3">
        <div className="relative flex items-center gap-0.5 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
          {SOUNDSCAPES.map((s) => {
            const Icon = s.icon;
            const selected = (settings.soundscape || "none") === s.id;
            return (
              <button
                key={s.id}
                onClick={() => onSetSoundscape(s.id)}
                className={cn(
                  "relative z-10 flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors duration-150",
                  selected
                    ? "text-[var(--primary-fg)]"
                    : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                )}
              >
                {selected && (
                  <motion.span
                    layoutId="soundscape-pill"
                    transition={SPRING}
                    className="absolute inset-0 -z-10 rounded-lg bg-[var(--primary)]"
                  />
                )}
                <Icon className="h-3.5 w-3.5" />
                <span>{s.label}</span>
              </button>
            );
          })}
        </div>

        <AnimatePresence>
          {(settings.soundscape || "none") !== "none" && (
            <motion.div
              initial={{ opacity: 0, width: 0 }}
              animate={{ opacity: 1, width: 132 }}
              exit={{ opacity: 0, width: 0 }}
              transition={{ duration: 0.18 }}
              className="flex items-center gap-2 overflow-hidden rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-2"
            >
              <Volume2 className="h-3.5 w-3.5 shrink-0 text-[var(--fg-muted)]" />
              <input
                type="range"
                min={0}
                max={100}
                value={Math.round((settings.soundVolume ?? 0.6) * 100)}
                onChange={(e) => onSetSoundVolume(Number(e.target.value) / 100)}
                className="h-1 w-full cursor-pointer accent-[var(--fg)]"
              />
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </div>
  );
}
