import { useEffect, useMemo, useRef, useState } from "react";
import { Dialog } from "@base-ui/react/dialog";
import {
  BarChart3,
  CheckSquare,
  Lock,
  Moon,
  Pause,
  PictureInPicture2,
  Play,
  RotateCcw,
  Search,
  Settings,
  SkipForward,
  Sun,
  Timer,
} from "lucide-react";
import { cn } from "../lib/utils";
import type { ProjectItem, TaskItem } from "../types";

export interface CommandPaletteProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  tasks: TaskItem[];
  projects: ProjectItem[];
  isRunning: boolean;
  isDark: boolean;
  strictMode: boolean;
  onNavigate: (tab: "timer" | "tasks" | "reports" | "settings") => void;
  onStartTask: (taskId: string) => void;
  onTogglePlay: () => void;
  onRestart: () => void;
  onSkip: () => void;
  onToggleMini: () => void;
  onToggleStrict: () => void;
  onToggleTheme: () => void;
}

interface PaletteCommand {
  id: string;
  group: "Actions" | "Navigation" | "Start Task";
  label: string;
  hint?: string;
  dotColor?: string;
  icon?: React.ReactNode;
  run: () => void;
}

export function CommandPalette({
  open,
  onOpenChange,
  tasks,
  projects,
  isRunning,
  isDark,
  strictMode,
  onNavigate,
  onStartTask,
  onTogglePlay,
  onRestart,
  onSkip,
  onToggleMini,
  onToggleStrict,
  onToggleTheme,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    setSelectedIndex(0);
    const id = requestAnimationFrame(() => {
      inputRef.current?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(id);
  }, [open]);

  const projectMap = useMemo(() => {
    const map = new Map<string, ProjectItem>();
    for (const p of projects) {
      if (!p.isDeleted) map.set(p.id, p);
    }
    return map;
  }, [projects]);

  const commands = useMemo<PaletteCommand[]>(() => {
    const list: PaletteCommand[] = [
      {
        id: "action-play",
        group: "Actions",
        label: isRunning ? "Pause timer" : "Start Focus",
        hint: "Space",
        icon: isRunning ? (
          <Pause className="h-4 w-4 stroke-[1.75]" />
        ) : (
          <Play className="h-4 w-4 stroke-[1.75]" />
        ),
        run: onTogglePlay,
      },
      {
        id: "action-restart",
        group: "Actions",
        label: "Restart current session",
        hint: "R",
        icon: <RotateCcw className="h-4 w-4 stroke-[1.75]" />,
        run: onRestart,
      },
      {
        id: "action-skip",
        group: "Actions",
        label: "Skip to next phase",
        icon: <SkipForward className="h-4 w-4 stroke-[1.75]" />,
        run: onSkip,
      },
      {
        id: "action-mini",
        group: "Actions",
        label: "Toggle Mini Island",
        hint: "Ctrl+Shift+M",
        icon: <PictureInPicture2 className="h-4 w-4 stroke-[1.75]" />,
        run: onToggleMini,
      },
      {
        id: "action-strict",
        group: "Actions",
        label: strictMode ? "Disable Strict mode" : "Enable Strict mode",
        icon: <Lock className="h-4 w-4 stroke-[1.75]" />,
        run: onToggleStrict,
      },
      {
        id: "action-theme",
        group: "Actions",
        label: isDark ? "Switch to Light theme" : "Switch to Dark theme",
        icon: isDark ? (
          <Sun className="h-4 w-4 stroke-[1.75]" />
        ) : (
          <Moon className="h-4 w-4 stroke-[1.75]" />
        ),
        run: onToggleTheme,
      },
      {
        id: "nav-timer",
        group: "Navigation",
        label: "Go to Timer",
        hint: "1",
        icon: <Timer className="h-4 w-4 stroke-[1.75]" />,
        run: () => onNavigate("timer"),
      },
      {
        id: "nav-tasks",
        group: "Navigation",
        label: "Go to Tasks",
        hint: "2",
        icon: <CheckSquare className="h-4 w-4 stroke-[1.75]" />,
        run: () => onNavigate("tasks"),
      },
      {
        id: "nav-reports",
        group: "Navigation",
        label: "Go to Reports",
        hint: "3",
        icon: <BarChart3 className="h-4 w-4 stroke-[1.75]" />,
        run: () => onNavigate("reports"),
      },
      {
        id: "nav-settings",
        group: "Navigation",
        label: "Go to Settings",
        hint: "4",
        icon: <Settings className="h-4 w-4 stroke-[1.75]" />,
        run: () => onNavigate("settings"),
      },
    ];

    const activeTasks = tasks
      .filter((t) => !t.isDeleted && !t.completed)
      .slice(0, 12);

    for (const t of activeTasks) {
      const proj = t.projectId ? projectMap.get(t.projectId) : undefined;
      list.push({
        id: `task-${t.id}`,
        group: "Start Task",
        label: t.title,
        hint: proj?.name,
        dotColor: proj?.color ?? "#a1a1aa",
        run: () => onStartTask(t.id),
      });
    }

    return list;
  }, [
    isRunning,
    isDark,
    strictMode,
    tasks,
    projectMap,
    onTogglePlay,
    onRestart,
    onSkip,
    onToggleMini,
    onToggleStrict,
    onToggleTheme,
    onNavigate,
    onStartTask,
  ]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return commands;
    return commands.filter(
      (c) =>
        c.label.toLowerCase().includes(q) ||
        c.group.toLowerCase().includes(q) ||
        (c.hint?.toLowerCase().includes(q) ?? false),
    );
  }, [commands, query]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [query]);

  const execute = (cmd: PaletteCommand | undefined) => {
    if (!cmd) return;
    onOpenChange(false);
    cmd.run();
  };

  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange} modal="trap-focus">
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 z-50 bg-black/50 transition-opacity duration-100 ease-out will-change-[opacity] data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
        <Dialog.Popup
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setSelectedIndex((i) =>
                filtered.length ? (i + 1) % filtered.length : 0,
              );
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setSelectedIndex((i) =>
                filtered.length
                  ? (i - 1 + filtered.length) % filtered.length
                  : 0,
              );
            } else if (e.key === "Enter") {
              e.preventDefault();
              execute(filtered[selectedIndex]);
            }
          }}
          className="fixed top-[18%] left-1/2 z-50 w-full max-w-[520px] -translate-x-1/2 transform-gpu overflow-hidden rounded-2xl border border-[var(--border)] bg-[var(--bg)] text-[var(--fg)] shadow-lg outline-none will-change-[transform,opacity] [contain:layout_paint] transition-[opacity,transform] duration-100 ease-out data-[starting-style]:-translate-y-2 data-[starting-style]:opacity-0 data-[ending-style]:-translate-y-2 data-[ending-style]:opacity-0"
        >
          <div className="flex items-center gap-3 border-b border-[var(--border)] px-4 py-3">
            <Search className="h-4 w-4 shrink-0 stroke-[1.8] text-[var(--fg-muted)]" />
            <input
              ref={inputRef}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Type a command or search tasks…"
              className="w-full bg-transparent text-[14px] text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:outline-none"
            />
            <kbd className="rounded-md border border-[var(--border)] bg-[var(--surface)] px-1.5 py-0.5 font-sans text-[11px] font-medium text-[var(--fg-muted)]">
              Esc
            </kbd>
          </div>

          <div className="max-h-[340px] overflow-y-auto p-2">
            {filtered.length === 0 ? (
              <div className="py-8 text-center text-[13px] text-[var(--fg-muted)]">
                No matching commands or tasks
              </div>
            ) : (
              filtered.map((cmd, idx) => {
                const prevGroup = idx > 0 ? filtered[idx - 1].group : null;
                const showGroup = cmd.group !== prevGroup;
                const active = idx === selectedIndex;

                return (
                  <div key={cmd.id}>
                    {showGroup && (
                      <div className="px-2.5 pt-2 pb-1 text-[11px] font-medium text-[var(--fg-muted)]">
                        {cmd.group}
                      </div>
                    )}
                    <button
                      type="button"
                      onMouseEnter={() => setSelectedIndex(idx)}
                      onClick={() => execute(cmd)}
                      className={cn(
                        "flex w-full cursor-pointer items-center justify-between gap-3 rounded-xl px-3 py-2 text-left text-[13.5px] transition-colors",
                        active
                          ? "bg-[var(--surface-elevated)] font-medium text-[var(--fg)]"
                          : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                      )}
                    >
                      <span className="flex min-w-0 items-center gap-2.5">
                        {cmd.icon ? (
                          <span className="shrink-0 opacity-80">{cmd.icon}</span>
                        ) : (
                          <span
                            className="h-2 w-2 shrink-0 rounded-full"
                            style={{ backgroundColor: cmd.dotColor }}
                          />
                        )}
                        <span className="truncate">{cmd.label}</span>
                      </span>
                      {cmd.hint && (
                        <span className="shrink-0 rounded-md border border-[var(--border)] bg-[var(--surface)] px-1.5 py-0.5 text-[11px] font-medium text-[var(--fg-muted)]">
                          {cmd.hint}
                        </span>
                      )}
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
