import { memo, useEffect, useMemo, useRef, useState } from "react";
import { AlertDialog } from "@base-ui/react/alert-dialog";
import { Dialog } from "@base-ui/react/dialog";
import { AnimatePresence, motion } from "motion/react";
import {
  Bell,
  Calendar,
  Check,
  ChevronDown,
  ChevronRight,
  Clock,
  FolderPlus,
  Pause,
  Pencil,
  Play,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { cn } from "../lib/utils";
import { DatePicker } from "./DatePicker";
import { ShredderCard } from "./ShredderCard";
import { SwipeRow } from "./SwipeRow";
import {
  CATEGORY_COLORS,
  WEEKDAY_LABELS,
  classifyTaskSchedule,
  formatScheduleBadge,
  getTodayIso,
  parseSubtasks,
  type ProjectItem,
  type ScheduleType,
  type SubtaskItem,
  type TaskFilterTab,
  type TaskInput,
  type TaskItem,
  type TaskPriority,
} from "../types";

const SPRING = { type: "spring" as const, stiffness: 460, damping: 34 };
const LIST_POP_SPRING = {
  type: "spring" as const,
  stiffness: 380,
  damping: 24,
  mass: 0.85,
};

const smootherstep = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);
const LIST_FADE_MASK = (() => {
  const steps = [0, 0.15, 0.3, 0.45, 0.6, 0.75, 0.9, 1];
  const top = steps.map(
    (t) =>
      `rgba(0, 0, 0, ${smootherstep(t).toFixed(3)}) calc(var(--al-fade-top) * ${t})`,
  );
  const bottom = [...steps]
    .reverse()
    .map(
      (t) =>
        `rgba(0, 0, 0, ${smootherstep(t).toFixed(3)}) calc(100% - var(--al-fade-bottom) * ${t})`,
    );
  return `linear-gradient(to bottom, ${[...top, ...bottom].join(", ")})`;
})();

interface TasksTabProps {
  tasks: TaskItem[];
  projects: ProjectItem[];
  activeTaskId?: string | null;
  isTimerRunning?: boolean;
  onCreateTask: (input: TaskInput) => Promise<void>;
  onUpdateTask: (id: string, input: TaskInput) => Promise<void>;
  onToggleCompleted: (id: string) => Promise<void>;
  onToggleSubtask: (taskId: string, subtaskId: string) => Promise<void>;
  onDeleteTask: (id: string) => Promise<void>;
  onStartTask: (id: string) => Promise<void>;
  onTogglePlay: () => Promise<void>;
  onCreateProject: (name: string, color: string) => Promise<void>;
  onDeleteProject: (id: string) => Promise<void>;
}

const FILTER_TABS: { id: TaskFilterTab; label: string }[] = [
  { id: "today", label: "Today" },
  { id: "planned", label: "Planned" },
  { id: "done", label: "Done" },
  { id: "all", label: "All" },
];

export const TasksTab = memo(function TasksTab({
  tasks,
  projects,
  activeTaskId,
  isTimerRunning = false,
  onCreateTask,
  onUpdateTask,
  onToggleCompleted,
  onToggleSubtask,
  onDeleteTask,
  onStartTask,
  onTogglePlay,
  onCreateProject,
  onDeleteProject,
}: TasksTabProps) {
  const [filterTab, setFilterTab] = useState<TaskFilterTab>("today");
  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(
    null,
  );
  const [search, setSearch] = useState("");
  const [quickTitle, setQuickTitle] = useState("");
  const [expandedTaskIds, setExpandedTaskIds] = useState<Set<string>>(
    () => new Set(),
  );

  const [addingProject, setAddingProject] = useState(false);
  const [newProjectName, setNewProjectName] = useState("");
  const [newProjectColor, setNewProjectColor] = useState(CATEGORY_COLORS[1]);

  const [modalOpen, setModalOpen] = useState(false);
  const [editingTask, setEditingTask] = useState<TaskItem | null>(null);
  const [formTitle, setFormTitle] = useState("");
  const [formProjectId, setFormProjectId] = useState<string>("");
  const [formSchedule, setFormSchedule] = useState<ScheduleType>("today");
  const [formDate, setFormDate] = useState(getTodayIso());
  const [formWeeklyDays, setFormWeeklyDays] = useState<number[]>([1, 3, 5]);
  const [formPriority, setFormPriority] = useState<TaskPriority>("medium");
  const [formIsFocusTask, setFormIsFocusTask] = useState(false);
  const [formPomos, setFormPomos] = useState(1);
  const [formDuration, setFormDuration] = useState<string>("");
  const [formReminderTime, setFormReminderTime] = useState<string>("");
  const [formSubtasks, setFormSubtasks] = useState<SubtaskItem[]>([]);
  const [newSubtaskText, setNewSubtaskText] = useState("");

  const [shreddingIds, setShreddingIds] = useState<Set<string>>(
    () => new Set(),
  );

  const startShredTask = (id: string) => {
    setShreddingIds((prev) => {
      if (prev.has(id)) return prev;
      const next = new Set(prev);
      next.add(id);
      return next;
    });
  };

  const finishShredTask = async (id: string) => {
    try {
      await onDeleteTask(id);
    } finally {
      setShreddingIds((prev) => {
        if (!prev.has(id)) return prev;
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
    }
  };

  const listScrollRef = useRef<HTMLDivElement>(null);
  const listKey = `${filterTab}-${selectedProjectId ?? "all"}`;

  const updateListFades = () => {
    const el = listScrollRef.current;
    if (!el) return;
    const maxFade = 44;
    const topFade = Math.min(maxFade, el.scrollTop);
    const remaining = el.scrollHeight - el.clientHeight - el.scrollTop;
    const bottomFade = Math.min(maxFade, Math.max(0, remaining));
    el.style.setProperty("--al-fade-top", `${topFade.toFixed(1)}px`);
    el.style.setProperty("--al-fade-bottom", `${bottomFade.toFixed(1)}px`);
  };

  useEffect(() => {
    const el = listScrollRef.current;
    if (!el) return;
    el.scrollTop = 0;
    const raf = requestAnimationFrame(updateListFades);
    return () => cancelAnimationFrame(raf);
  }, [listKey, tasks.length]);

  const [confirmDelete, setConfirmDelete] = useState<
    | { kind: "task"; id: string; label: string }
    | { kind: "project"; id: string; label: string }
    | null
  >(null);

  const todayIso = getTodayIso();

  const taskMetaMap = useMemo(() => {
    const map = new Map<
      string,
      { subtasks: SubtaskItem[]; scheduleBadge: string | null }
    >();
    for (const t of tasks) {
      map.set(t.id, {
        subtasks: parseSubtasks(t.subtasksJson),
        scheduleBadge: formatScheduleBadge(t),
      });
    }
    return map;
  }, [tasks]);

  const activeProjects = useMemo(
    () => projects.filter((p) => !p.isDeleted),
    [projects],
  );

  const projectMap = useMemo(() => {
    const map = new Map<string, ProjectItem>();
    for (const p of activeProjects) map.set(p.id, p);
    return map;
  }, [activeProjects]);

  const liveTasks = useMemo(
    () => tasks.filter((t) => !t.isDeleted),
    [tasks],
  );

  const counts = useMemo(() => {
    let today = 0;
    let planned = 0;
    let done = 0;
    for (const t of liveTasks) {
      if (t.completed) {
        done++;
      } else {
        const cls = classifyTaskSchedule(t, todayIso);
        if (cls.inToday) today++;
        if (cls.inPlanned) planned++;
      }
    }
    return { today, planned, done, all: liveTasks.length };
  }, [liveTasks, todayIso]);

  const projectCounts = useMemo(() => {
    const map = new Map<string, number>();
    for (const t of liveTasks) {
      if (!t.completed && t.projectId) {
        map.set(t.projectId, (map.get(t.projectId) ?? 0) + 1);
      }
    }
    return map;
  }, [liveTasks]);

  const visibleTasks = useMemo(() => {
    const q = search.trim().toLowerCase();
    return liveTasks
      .filter((t) => {
        if (selectedProjectId && t.projectId !== selectedProjectId) return false;
        if (q && !t.title.toLowerCase().includes(q)) return false;
        if (filterTab === "done") return t.completed;
        if (filterTab === "all") return true;
        if (t.completed) return false;
        const cls = classifyTaskSchedule(t, todayIso);
        return filterTab === "today" ? cls.inToday : cls.inPlanned;
      })
      .sort((a, b) => {
        if (a.completed !== b.completed) return a.completed ? 1 : -1;
        const pRank = (p: string) =>
          p.toLowerCase() === "high" ? 0 : p.toLowerCase() === "medium" ? 1 : 2;
        const pr = pRank(a.priority) - pRank(b.priority);
        if (pr !== 0) return pr;
        return b.updatedAt - a.updatedAt;
      });
  }, [liveTasks, selectedProjectId, search, filterTab, todayIso]);

  const openCreateModal = (initialTitle = "") => {
    setEditingTask(null);
    setFormTitle(initialTitle);
    setFormProjectId(selectedProjectId ?? "");
    setFormSchedule(filterTab === "planned" ? "date" : "today");
    setFormDate(todayIso);
    setFormWeeklyDays([1, 3, 5]);
    setFormPriority("medium");
    setFormIsFocusTask(false);
    setFormPomos(1);
    setFormDuration("");
    setFormReminderTime("");
    setFormSubtasks([]);
    setNewSubtaskText("");
    setModalOpen(true);
  };

  const openEditModal = (task: TaskItem) => {
    setEditingTask(task);
    setFormTitle(task.title);
    setFormProjectId(task.projectId ?? "");
    const st = (task.scheduleType || "today").toLowerCase();
    const mapped: ScheduleType =
      st === "daily"
        ? "daily"
        : st === "weekly"
          ? "weekly"
          : st === "date" || st === "specific_date" || st === "planned"
            ? "date"
            : st === "none"
              ? "none"
              : "today";
    setFormSchedule(mapped);
    setFormDate(task.scheduledDate || todayIso);
    const days = (task.weeklyDaysCsv || "")
      .split(",")
      .map((s) => parseInt(s.trim(), 10))
      .filter((n) => n >= 1 && n <= 7);
    setFormWeeklyDays(days.length ? days : [1, 3, 5]);
    const pr = task.priority.toLowerCase();
    setFormPriority(pr === "high" || pr === "low" ? pr : "medium");
    const hasPomos = (task.estimatedPomos || 0) > 0;
    setFormIsFocusTask(hasPomos);
    setFormPomos(Math.max(1, task.estimatedPomos || 1));
    setFormDuration(task.durationMinutes ? String(task.durationMinutes) : "");
    setFormReminderTime(task.reminderTime || "");
    setFormSubtasks(parseSubtasks(task.subtasksJson));
    setNewSubtaskText("");
    setModalOpen(true);
  };

  const handleQuickAdd = async () => {
    const title = quickTitle.trim();
    if (!title) return;
    setQuickTitle("");
    if (filterTab === "done") setFilterTab("today");
    await onCreateTask({
      title,
      projectId: selectedProjectId,
      estimatedPomos: 0,
      priority: "medium",
      scheduleType: filterTab === "planned" ? "daily" : "today",
      scheduledDate: null,
      weeklyDaysCsv: null,
      subtasksJson: "[]",
      durationMinutes: null,
      reminderTime: null,
    });
  };

  const handleSaveModal = async () => {
    const title = formTitle.trim();
    if (!title) return;
    const durNum = parseInt(formDuration, 10);
    const input: TaskInput = {
      title,
      projectId: formProjectId || null,
      estimatedPomos: formIsFocusTask ? Math.max(1, formPomos) : 0,
      priority: formPriority,
      scheduleType: formSchedule,
      scheduledDate: formSchedule === "date" ? formDate || todayIso : null,
      weeklyDaysCsv:
        formSchedule === "weekly"
          ? [...formWeeklyDays].sort((a, b) => a - b).join(",")
          : null,
      subtasksJson: JSON.stringify(formSubtasks),
      durationMinutes:
        formIsFocusTask && !Number.isNaN(durNum) && durNum > 0 ? durNum : null,
      reminderTime:
        formSchedule !== "none" && formReminderTime.trim()
          ? formReminderTime.trim()
          : null,
    };
    if (editingTask) {
      await onUpdateTask(editingTask.id, input);
    } else {
      await onCreateTask(input);
    }
    setModalOpen(false);
  };

  const handleAddProject = async () => {
    const name = newProjectName.trim();
    if (!name) return;
    await onCreateProject(name, newProjectColor);
    setNewProjectName("");
    setAddingProject(false);
  };

  const toggleExpand = (id: string) => {
    setExpandedTaskIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const activeTotalCount = useMemo(
    () => liveTasks.filter((t) => !t.completed).length,
    [liveTasks],
  );
  const currentTabLabel =
    FILTER_TABS.find((t) => t.id === filterTab)?.label ?? "Tasks";
  const selectedProject = selectedProjectId
    ? projectMap.get(selectedProjectId)
    : undefined;
  const hasActiveFilters = Boolean(search.trim() || selectedProjectId);

  return (
    <div className="flex h-full w-full justify-center overflow-hidden">
      <div className="flex h-full w-full max-w-[1260px] gap-6 overflow-hidden">
        {/* Left Sidebar (240px) */}
        <aside className="flex max-h-full w-60 shrink-0 flex-col self-start overflow-y-auto rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-3.5">
          {/* Views */}
          <div className="isolate space-y-1">
            <div className="px-3 pb-1.5 text-[12px] font-medium text-[var(--fg-muted)]">
              Views
            </div>
            {FILTER_TABS.map((tab) => {
              const active = filterTab === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setFilterTab(tab.id)}
                  className={cn(
                    "relative z-10 flex h-9 w-full items-center justify-between rounded-xl px-3 text-[14px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/30",
                    active
                      ? "text-[var(--primary-fg)]"
                      : "text-[var(--fg-muted)] hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]",
                  )}
                >
                  {active && (
                    <motion.span
                      layoutId="tasks-sidebar-pill"
                      transition={SPRING}
                      className="absolute inset-0 -z-10 rounded-xl bg-[var(--primary)] shadow-xs"
                    />
                  )}
                  <span>{tab.label}</span>
                  <span
                    className={cn(
                      "tabular-nums text-[12px]",
                      active ? "opacity-80" : "opacity-65",
                    )}
                  >
                    {counts[tab.id]}
                  </span>
                </button>
              );
            })}
          </div>

          {/* Categories */}
          <div className="mt-6 flex flex-1 flex-col space-y-1">
            <div className="flex items-center justify-between px-3 pb-2">
              <span className="text-[12px] font-medium text-[var(--fg-muted)]">
                Categories
              </span>
              <motion.button
                type="button"
                whileTap={{ scale: 0.92 }}
                onClick={() => setAddingProject((v) => !v)}
                title="Add category"
                aria-label="Add category"
                className="-mr-1.5 flex h-7 w-7 items-center justify-center rounded-lg text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/30"
              >
                <FolderPlus className="h-4 w-4 stroke-[1.6]" />
              </motion.button>
            </div>

            <button
              type="button"
              onClick={() => setSelectedProjectId(null)}
              className={cn(
                "flex h-9 w-full items-center justify-between rounded-xl px-3 text-[14px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/30",
                selectedProjectId === null
                  ? "bg-[var(--surface-elevated)] text-[var(--fg)]"
                  : "text-[var(--fg-muted)] hover:bg-[var(--surface)] hover:text-[var(--fg)]",
              )}
            >
              <span>All categories</span>
              <span className="tabular-nums text-[12px] opacity-65">
                {activeTotalCount}
              </span>
            </button>

            <AnimatePresence initial={false}>
              {activeProjects.map((p) => {
                const selected = selectedProjectId === p.id;
                return (
                  <motion.div
                    key={p.id}
                    initial={{ opacity: 0, y: 4 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0 }}
                    transition={{ duration: 0.12 }}
                    onClick={() => setSelectedProjectId(selected ? null : p.id)}
                    className={cn(
                      "group flex h-9 cursor-pointer items-center justify-between rounded-xl px-3 text-[14px] transition-colors",
                      selected
                        ? "bg-[var(--surface-elevated)] font-medium text-[var(--fg)]"
                        : "text-[var(--fg-muted)] hover:bg-[var(--surface-elevated)]/60 hover:text-[var(--fg)]",
                    )}
                  >
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        setSelectedProjectId(selected ? null : p.id);
                      }}
                      className="flex h-full min-w-0 flex-1 items-center gap-2.5 text-left focus-visible:outline-none"
                    >
                      <span
                        className="h-2.5 w-2.5 shrink-0 rounded-full"
                        style={{ backgroundColor: p.color }}
                      />
                      <span className="truncate">{p.name}</span>
                    </button>
                    <div className="flex shrink-0 items-center">
                      <span className="tabular-nums text-[12px] opacity-65 group-hover:hidden group-focus-within:hidden">
                        {projectCounts.get(p.id) ?? 0}
                      </span>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          setConfirmDelete({
                            kind: "project",
                            id: p.id,
                            label: p.name,
                          });
                        }}
                        title="Delete category"
                        aria-label={`Delete category ${p.name}`}
                        className="-mr-1 hidden h-6 w-6 items-center justify-center rounded-md text-[var(--fg-muted)] hover:bg-[var(--bg)] hover:text-[#ef4444] group-hover:flex group-focus-within:flex focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#ef4444]/40"
                      >
                        <Trash2 className="h-3.5 w-3.5 stroke-[1.6]" />
                      </button>
                    </div>
                  </motion.div>
                );
              })}
            </AnimatePresence>

            {/* Inline Add Category Form */}
            <AnimatePresence>
              {addingProject && (
                <motion.div
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: "auto" }}
                  exit={{ opacity: 0, height: 0 }}
                  className="overflow-hidden pt-2"
                >
                  <div className="space-y-3 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-3">
                    <input
                      value={newProjectName}
                      onChange={(e) => setNewProjectName(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") handleAddProject();
                        if (e.key === "Escape") setAddingProject(false);
                      }}
                      placeholder="Category name"
                      autoFocus
                      className="h-9 w-full rounded-lg border border-[var(--border)] bg-[var(--bg)] px-3 text-[14px] text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:border-[var(--fg)] focus:outline-none"
                    />
                    <div className="flex flex-wrap gap-2">
                      {CATEGORY_COLORS.map((hex) => (
                        <button
                          key={hex}
                          type="button"
                          aria-label={`Color ${hex}`}
                          onClick={() => setNewProjectColor(hex)}
                          className={cn(
                            "h-5 w-5 rounded-full transition-transform",
                            newProjectColor === hex
                              ? "scale-110 ring-2 ring-[var(--fg)] ring-offset-2 ring-offset-[var(--surface)]"
                              : "opacity-75 hover:opacity-100",
                          )}
                          style={{ backgroundColor: hex }}
                        />
                      ))}
                    </div>
                    <div className="flex justify-end gap-2">
                      <button
                        type="button"
                        onClick={() => setAddingProject(false)}
                        className="rounded-lg px-2.5 py-1.5 text-[12px] text-[var(--fg-muted)] hover:text-[var(--fg)]"
                      >
                        Cancel
                      </button>
                      <button
                        type="button"
                        disabled={!newProjectName.trim()}
                        onClick={handleAddProject}
                        className="rounded-lg bg-[var(--primary)] px-3 py-1.5 text-[12px] font-medium text-[var(--primary-fg)] transition-opacity disabled:opacity-40"
                      >
                        Add
                      </button>
                    </div>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        </aside>

        {/* Main Column */}
        <section className="flex min-w-0 flex-1 flex-col gap-4 overflow-hidden">
          {/* View Context Header */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2.5">
              <h1 className="text-[18px] font-medium tracking-tight text-[var(--fg)]">
                {currentTabLabel}
              </h1>
              <span className="tabular-nums text-[13px] text-[var(--fg-muted)]">
                {visibleTasks.length}{" "}
                {visibleTasks.length === 1 ? "task" : "tasks"}
              </span>
              {selectedProject && (
                <button
                  type="button"
                  onClick={() => setSelectedProjectId(null)}
                  className="inline-flex h-6 items-center gap-1.5 rounded-md border border-[var(--border)] bg-[var(--surface)] px-2 text-[12px] font-medium text-[var(--fg)] transition-colors hover:bg-[var(--surface-elevated)]"
                >
                  <span
                    className="h-2 w-2 rounded-full"
                    style={{ backgroundColor: selectedProject.color }}
                  />
                  <span>{selectedProject.name}</span>
                  <X className="h-3 w-3 text-[var(--fg-muted)]" />
                </button>
              )}
            </div>
          </div>

          {/* Quick Add & Search Row */}
          <div className="flex items-center gap-3">
            <div className="flex h-11 flex-1 items-center gap-2.5 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3.5 pr-1.5 focus-within:border-[var(--fg)]/45">
              <Plus className="h-4 w-4 shrink-0 stroke-[1.6] text-[var(--fg-muted)]" />
              <input
                value={quickTitle}
                onChange={(e) => setQuickTitle(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleQuickAdd();
                }}
                placeholder="Add a task and press Enter"
                className="w-full bg-transparent text-[14px] text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:outline-none"
              />
              <motion.button
                type="button"
                whileTap={{ scale: 0.96 }}
                onClick={() => openCreateModal(quickTitle)}
                className="h-8 shrink-0 rounded-lg border border-[var(--border)] bg-[var(--bg)] px-3 text-[13px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/30"
              >
                Details
              </motion.button>
              <motion.button
                type="button"
                whileTap={{ scale: 0.96 }}
                disabled={!quickTitle.trim()}
                onClick={handleQuickAdd}
                className="h-8 shrink-0 rounded-lg bg-[var(--primary)] px-3.5 text-[13px] font-medium text-[var(--primary-fg)] transition-colors disabled:bg-[var(--surface-elevated)] disabled:text-[var(--fg-muted)]"
              >
                Add
              </motion.button>
            </div>

            <div className="flex h-11 w-60 items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 focus-within:border-[var(--fg)]/45">
              <Search className="h-4 w-4 shrink-0 stroke-[1.6] text-[var(--fg-muted)]" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search tasks"
                className="w-full bg-transparent text-[14px] text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:outline-none"
              />
              <AnimatePresence>
                {search && (
                  <motion.button
                    type="button"
                    aria-label="Clear search"
                    initial={{ opacity: 0, scale: 0.85 }}
                    animate={{ opacity: 1, scale: 1 }}
                    exit={{ opacity: 0, scale: 0.85 }}
                    onClick={() => setSearch("")}
                    className="text-[var(--fg-muted)] hover:text-[var(--fg)]"
                  >
                    <X className="h-4 w-4" />
                  </motion.button>
                )}
              </AnimatePresence>
            </div>
          </div>

          {/* Task List (React Bits AnimatedList: staggered pop + smooth edge fades + hidden scrollbar) */}
          <div
            ref={listScrollRef}
            onScroll={updateListFades}
            style={{
              maskImage: LIST_FADE_MASK,
              WebkitMaskImage: LIST_FADE_MASK,
            }}
            className="flex-1 overflow-y-auto pb-4 [contain:layout_paint] [--al-fade-bottom:0px] [--al-fade-top:0px] [&::-webkit-scrollbar]:hidden"
          >
            {visibleTasks.length === 0 ? (
              <motion.div
                key={`empty-${listKey}`}
                initial={{ opacity: 0, y: 10, scale: 0.96 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                transition={LIST_POP_SPRING}
                className="flex h-60 flex-col items-center justify-center rounded-2xl border border-dashed border-[var(--border)] px-6 text-center"
              >
                <p className="text-[15px] font-medium text-[var(--fg)]">
                  {hasActiveFilters
                    ? "No matching tasks"
                    : `No tasks in ${currentTabLabel}`}
                </p>
                <p className="mt-1.5 text-[13px] text-[var(--fg-muted)]">
                  {hasActiveFilters
                    ? "Try clearing your search or category filter"
                    : "Add a task above or click Details for schedule and subtasks"}
                </p>
                {hasActiveFilters && (
                  <button
                    type="button"
                    onClick={() => {
                      setSearch("");
                      setSelectedProjectId(null);
                    }}
                    className="mt-3.5 h-8 rounded-lg border border-[var(--border)] bg-[var(--surface)] px-3 text-[12px] font-medium text-[var(--fg)] transition-colors hover:bg-[var(--surface-elevated)]"
                  >
                    Clear filters
                  </button>
                )}
              </motion.div>
            ) : (
              <div key={listKey} className="space-y-2">
                <AnimatePresence initial={true}>
                  {visibleTasks.map((task, idx) => {
                    const proj = task.projectId
                      ? projectMap.get(task.projectId)
                      : undefined;
                    const meta = taskMetaMap.get(task.id);
                    const subtasks = meta?.subtasks ?? [];
                    const expanded = expandedTaskIds.has(task.id);
                    const scheduleBadge = meta?.scheduleBadge ?? null;
                    const isActive = task.id === activeTaskId;

                    return (
                      <motion.div
                        key={task.id}
                        initial={{ opacity: 0, y: 12, scale: 0.92 }}
                        animate={{ opacity: 1, y: 0, scale: 1 }}
                        exit={{ opacity: 0, scale: 0.95 }}
                        transition={{
                          ...LIST_POP_SPRING,
                          delay: Math.min(idx * 0.042, 0.28),
                          opacity: {
                            duration: 0.22,
                            delay: Math.min(idx * 0.042, 0.28),
                            ease: [0.22, 1, 0.36, 1],
                          },
                        }}
                      >
                      <ShredderCard
                        shredding={shreddingIds.has(task.id)}
                        onShredComplete={() => void finishShredTask(task.id)}
                      >
                        <SwipeRow
                          disabled={shreddingIds.has(task.id)}
                          actions={[
                            {
                              id: "delete",
                              label: "Shred",
                              color: "#ef4444",
                              dismiss: true,
                              icon: <Trash2 className="h-4 w-4 stroke-[1.8]" />,
                              onSelect: () => startShredTask(task.id),
                            },
                            {
                              id: "edit",
                              label: "Edit",
                              color: "#3f3f46",
                              icon: <Pencil className="h-4 w-4 stroke-[1.8]" />,
                              onSelect: () => openEditModal(task),
                            },
                          ]}
                        >
                          <div
                            className={cn(
                              "group rounded-2xl border bg-[var(--surface)] px-4 py-3 transition-colors hover:bg-[var(--surface-elevated)]/60",
                              isActive
                                ? "border-[var(--fg)]/40"
                                : "border-[var(--border)]",
                            )}
                          >
                            <div className="flex items-center gap-3.5">
                        {/* Tactile Checkbox */}
                        <motion.button
                          type="button"
                          whileTap={{ scale: 0.88 }}
                          onClick={() => onToggleCompleted(task.id)}
                          aria-label="Toggle completed"
                          className={cn(
                            "flex h-5 w-5 shrink-0 items-center justify-center rounded-[6px] border transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35",
                            task.completed
                              ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                              : "border-[var(--border)] bg-[var(--bg)] hover:border-[var(--fg-muted)]",
                          )}
                        >
                          {task.completed && (
                            <Check className="h-3.5 w-3.5 stroke-[2.5]" />
                          )}
                        </motion.button>

                        {/* Main Content */}
                        <div
                          className="min-w-0 flex-1 cursor-default"
                          onDoubleClick={() => openEditModal(task)}
                        >
                          <div className="flex items-center gap-2">
                            <span
                              className={cn(
                                "truncate text-[14px] leading-snug font-medium transition-opacity",
                                task.completed
                                  ? "text-[var(--fg-muted)] line-through opacity-70"
                                  : "text-[var(--fg)]",
                              )}
                            >
                              {task.title}
                            </span>
                            {isActive && (
                              <span className="shrink-0 rounded-md bg-[var(--accent-orange)]/15 px-2 py-0.5 text-[12px] font-medium text-[var(--accent-orange)]">
                                Active
                              </span>
                            )}
                          </div>

                          <div className="mt-1.5 flex flex-wrap items-center gap-3 text-[12px] text-[var(--fg-muted)]">
                            {proj && (
                              <span className="inline-flex items-center gap-1.5 rounded-md border border-[var(--border)] bg-[var(--bg)] px-2 py-0.5 text-[12px]">
                                <span
                                  className="h-2 w-2 rounded-full"
                                  style={{ backgroundColor: proj.color }}
                                />
                                {proj.name}
                              </span>
                            )}
                            {scheduleBadge && (
                              <span className="inline-flex items-center gap-1">
                                <Calendar className="h-3.5 w-3.5 opacity-75" />
                                {scheduleBadge}
                              </span>
                            )}
                            {task.reminderTime && (
                              <span className="inline-flex items-center gap-1 tabular-nums">
                                <Bell className="h-3.5 w-3.5 opacity-75" />
                                {task.reminderTime}
                              </span>
                            )}
                          </div>
                        </div>

                        {/* Right-aligned Numeric & Subtask Cluster */}
                        <div className="hidden shrink-0 items-center gap-3 text-[12px] text-[var(--fg-muted)] sm:flex">
                          {subtasks.length > 0 && (
                            <button
                              type="button"
                              onClick={() => toggleExpand(task.id)}
                              className="inline-flex items-center gap-1 rounded-md border border-[var(--border)] bg-[var(--bg)] px-2 py-0.5 tabular-nums transition-colors hover:text-[var(--fg)]"
                            >
                              {expanded ? (
                                <ChevronDown className="h-3.5 w-3.5" />
                              ) : (
                                <ChevronRight className="h-3.5 w-3.5" />
                              )}
                              {subtasks.filter((s) => s.completed).length}/
                              {subtasks.length}
                            </button>
                          )}
                          {(task.estimatedPomos || 0) > 0 && task.durationMinutes && (
                            <span className="inline-flex items-center gap-1 tabular-nums">
                              <Clock className="h-3.5 w-3.5 opacity-75" />
                              {task.durationMinutes}m
                            </span>
                          )}
                          {(task.estimatedPomos || 0) > 0 && (
                            <span className="rounded-md bg-[var(--surface-elevated)] px-2 py-0.5 font-medium tabular-nums text-[var(--fg)]">
                              {task.completedPomos}/{task.estimatedPomos} pomos
                            </span>
                          )}
                        </div>

                        {/* Row Actions (Edit/Trash smoothly extend open on hover; zero dead gap at rest) */}
                        <div className="flex shrink-0 items-center">
                          <div
                            className={cn(
                              "flex max-w-0 scale-90 items-center gap-1 overflow-hidden opacity-0 transition-[max-width,opacity,transform,margin] duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover:max-w-[72px] group-hover:scale-100 group-hover:opacity-100 group-focus-within:max-w-[72px] group-focus-within:scale-100 group-focus-within:opacity-100",
                              !task.completed &&
                                (task.estimatedPomos || 0) > 0 &&
                                "group-hover:mr-2 group-focus-within:mr-2",
                            )}
                          >
                            <motion.button
                              type="button"
                              whileTap={{ scale: 0.92 }}
                              onClick={() => openEditModal(task)}
                              title="Edit task"
                              aria-label={`Edit ${task.title}`}
                              className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--fg-muted)] transition-colors hover:bg-[var(--bg)] hover:text-[var(--fg)]"
                            >
                              <Pencil className="h-3.5 w-3.5 stroke-[1.75]" />
                            </motion.button>
                            <motion.button
                              type="button"
                              whileTap={{ scale: 0.92 }}
                              onClick={() => startShredTask(task.id)}
                              title="Shred task"
                              aria-label={`Delete ${task.title}`}
                              className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--fg-muted)] transition-colors hover:bg-[var(--bg)] hover:text-[#ef4444]"
                            >
                              <Trash2 className="h-3.5 w-3.5 stroke-[1.75]" />
                            </motion.button>
                          </div>
                          {!task.completed && (task.estimatedPomos || 0) > 0 && (
                            <motion.button
                              type="button"
                              whileTap={{ scale: 0.92 }}
                              onClick={() =>
                                isActive ? onTogglePlay() : onStartTask(task.id)
                              }
                              title={
                                isActive && isTimerRunning
                                  ? "Pause Focus"
                                  : isActive
                                    ? "Resume Focus"
                                    : "Start Focus on this task"
                              }
                              aria-label={
                                isActive && isTimerRunning
                                  ? `Pause Focus on ${task.title}`
                                  : `Start Focus on ${task.title}`
                              }
                              className={cn(
                                "flex h-8 w-8 items-center justify-center rounded-lg transition-[background-color,color,opacity]",
                                isActive
                                  ? "bg-[var(--accent-orange)] text-white"
                                  : "bg-[var(--surface-elevated)] text-[var(--fg)] opacity-75 hover:bg-[var(--primary)] hover:text-[var(--primary-fg)] group-hover:bg-[var(--primary)] group-hover:text-[var(--primary-fg)] group-hover:opacity-100",
                              )}
                            >
                              {isActive && isTimerRunning ? (
                                <Pause className="h-3.5 w-3.5 fill-current" />
                              ) : (
                                <Play className="ml-0.5 h-3.5 w-3.5 fill-current" />
                              )}
                            </motion.button>
                          )}
                        </div>
                      </div>

                      {/* Expandable Subtasks */}
                      {expanded && subtasks.length > 0 && (
                        <div className="mt-3 ml-8 space-y-1.5 border-t border-[var(--border)] pt-2.5">
                          {subtasks.map((sub) => (
                            <button
                              key={sub.id}
                              type="button"
                              onClick={() => onToggleSubtask(task.id, sub.id)}
                              className="flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left text-[13px] hover:bg-[var(--bg)]"
                            >
                              <span
                                className={cn(
                                  "flex h-4 w-4 shrink-0 items-center justify-center rounded-[5px] border",
                                  sub.completed
                                    ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                                    : "border-[var(--border)] bg-[var(--bg)]",
                                )}
                              >
                                {sub.completed && (
                                  <Check className="h-3 w-3 stroke-[2.5]" />
                                )}
                              </span>
                              <span
                                className={cn(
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
                        </SwipeRow>
                      </ShredderCard>
                    </motion.div>
                  );
                })}
              </AnimatePresence>
              </div>
            )}
          </div>
        </section>
      </div>

      {/* Task Create / Edit Modal */}
      <Dialog.Root
        open={modalOpen}
        onOpenChange={setModalOpen}
        modal="trap-focus"
      >
        <Dialog.Portal>
          <Dialog.Backdrop className="fixed inset-0 z-40 bg-black/55 transition-opacity duration-100 ease-out will-change-[opacity] data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
          <Dialog.Popup
            onKeyDown={(e) => {
              if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
                e.preventDefault();
                handleSaveModal();
              }
            }}
            className="fixed top-1/2 left-1/2 z-50 max-h-[85vh] w-full max-w-lg -translate-x-1/2 -translate-y-1/2 transform-gpu overflow-y-auto rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-6 text-[var(--fg)] shadow-lg outline-none will-change-[transform,opacity] [contain:layout_paint] transition-[opacity,transform] duration-100 ease-out data-[starting-style]:scale-[0.98] data-[starting-style]:opacity-0 data-[ending-style]:scale-[0.98] data-[ending-style]:opacity-0"
          >
            <div className="mb-5 flex items-center justify-between">
              <Dialog.Title className="text-[16px] font-medium">
                {editingTask ? "Edit task" : "New task"}
              </Dialog.Title>
              <Dialog.Close className="rounded-lg p-1.5 text-[var(--fg-muted)] hover:bg-[var(--surface)] hover:text-[var(--fg)]">
                <X className="h-4 w-4" />
              </Dialog.Close>
            </div>

            <div className="space-y-4 text-[13px]">
              <div>
                <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                  Title
                </label>
                <input
                  value={formTitle}
                  onChange={(e) => setFormTitle(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      handleSaveModal();
                    }
                  }}
                  placeholder="What are you focusing on?"
                  autoFocus
                  className="h-10 w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3.5 text-[14px] focus:border-[var(--fg)] focus:outline-none"
                />
              </div>

              <div>
                <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                  Category
                </label>
                <div className="flex flex-wrap gap-1.5">
                  <button
                    type="button"
                    onClick={() => setFormProjectId("")}
                    className={cn(
                      "inline-flex h-8 items-center gap-1.5 rounded-lg border px-2.5 text-[13px] font-medium transition-colors",
                      formProjectId === ""
                        ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                        : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                    )}
                  >
                    None
                  </button>
                  {activeProjects.map((p) => {
                    const selected = formProjectId === p.id;
                    return (
                      <button
                        key={p.id}
                        type="button"
                        onClick={() => setFormProjectId(p.id)}
                        className={cn(
                          "inline-flex h-8 items-center gap-1.5 rounded-lg border px-2.5 text-[13px] font-medium transition-colors",
                          selected
                            ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                            : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                        )}
                      >
                        <span
                          className="h-2 w-2 shrink-0 rounded-full"
                          style={{ backgroundColor: p.color }}
                        />
                        <span>{p.name}</span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div>
                <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                  Priority
                </label>
                <div className="grid h-10 grid-cols-3 gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
                  {(["low", "medium", "high"] as TaskPriority[]).map((p) => (
                    <button
                      key={p}
                      type="button"
                      onClick={() => setFormPriority(p)}
                      className={cn(
                        "rounded-lg text-[13px] font-medium capitalize transition-colors",
                        formPriority === p
                          ? "bg-[var(--primary)] text-[var(--primary-fg)]"
                          : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                      )}
                    >
                      {p}
                    </button>
                  ))}
                </div>
              </div>

              {/* Schedule */}
              <div>
                <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                  Schedule
                </label>
                <div className="grid h-10 grid-cols-5 gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
                  {(
                    [
                      ["today", "Today"],
                      ["daily", "Daily"],
                      ["weekly", "Weekly"],
                      ["date", "Date"],
                      ["none", "None"],
                    ] as [ScheduleType, string][]
                  ).map(([val, label]) => (
                    <button
                      key={val}
                      type="button"
                      onClick={() => setFormSchedule(val)}
                      className={cn(
                        "rounded-lg text-[13px] font-medium transition-colors",
                        formSchedule === val
                          ? "bg-[var(--primary)] text-[var(--primary-fg)]"
                          : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                      )}
                    >
                      {label}
                    </button>
                  ))}
                </div>

                {formSchedule === "date" && (
                  <DatePicker value={formDate} onChange={setFormDate} />
                )}

                {formSchedule === "weekly" && (
                  <div className="mt-2 flex gap-1.5">
                    {WEEKDAY_LABELS.map((d) => {
                      const active = formWeeklyDays.includes(d.num);
                      return (
                        <button
                          key={d.num}
                          type="button"
                          onClick={() =>
                            setFormWeeklyDays((prev) =>
                              prev.includes(d.num)
                                ? prev.filter((x) => x !== d.num)
                                : [...prev, d.num],
                            )
                          }
                          className={cn(
                            "h-9 flex-1 rounded-lg border text-[12px] font-medium transition-colors",
                            active
                              ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                              : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)]",
                          )}
                        >
                          {d.short}
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>

              {/* Reminder (only when scheduled) */}
              {formSchedule !== "none" && (
                <div>
                  <div className="mb-1.5 flex items-center justify-between">
                    <label className="text-[12px] font-medium text-[var(--fg-muted)]">
                      Reminder
                    </label>
                    {formReminderTime && (
                      <button
                        type="button"
                        onClick={() => setFormReminderTime("")}
                        className="text-[12px] text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)]"
                      >
                        Clear
                      </button>
                    )}
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="relative flex h-10 w-[132px] shrink-0 items-center rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3">
                      <Bell className="mr-2 h-3.5 w-3.5 shrink-0 text-[var(--fg-muted)]" />
                      <input
                        type="time"
                        value={formReminderTime}
                        onChange={(e) => setFormReminderTime(e.target.value)}
                        aria-label="Reminder time"
                        className="w-full bg-transparent text-[13px] font-medium tabular-nums text-[var(--fg)] focus:outline-none"
                      />
                    </div>
                    <div className="grid flex-1 grid-cols-4 gap-1.5">
                      {["09:00", "13:00", "16:00", "20:00"].map((preset) => (
                        <button
                          key={preset}
                          type="button"
                          onClick={() =>
                            setFormReminderTime(
                              formReminderTime === preset ? "" : preset,
                            )
                          }
                          className={cn(
                            "h-10 rounded-xl border text-[12px] font-medium tabular-nums transition-colors",
                            formReminderTime === preset
                              ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                              : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                          )}
                        >
                          {preset}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              )}

              {/* Task Type: Quick task vs Focus task */}
              <div>
                <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                  Task type
                </label>
                <div className="grid h-10 grid-cols-2 gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
                  <button
                    type="button"
                    onClick={() => setFormIsFocusTask(false)}
                    className={cn(
                      "rounded-lg text-[13px] font-medium transition-colors",
                      !formIsFocusTask
                        ? "bg-[var(--primary)] text-[var(--primary-fg)]"
                        : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                    )}
                  >
                    Quick task
                  </button>
                  <button
                    type="button"
                    onClick={() => setFormIsFocusTask(true)}
                    className={cn(
                      "rounded-lg text-[13px] font-medium transition-colors",
                      formIsFocusTask
                        ? "bg-[var(--primary)] text-[var(--primary-fg)]"
                        : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                    )}
                  >
                    Focus task (Pomodoro)
                  </button>
                </div>
              </div>

              {/* Pomos + Custom Duration (Focus tasks only) */}
              {formIsFocusTask && (
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                      Estimated pomos
                    </label>
                    <div className="flex h-10 items-center justify-between rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2">
                      <button
                        type="button"
                        onClick={() => setFormPomos((p) => Math.max(1, p - 1))}
                        className="flex h-7 w-7 items-center justify-center rounded-lg text-[15px] hover:bg-[var(--surface-elevated)]"
                      >
                        −
                      </button>
                      <span className="tabular-nums text-[14px] font-medium">
                        {formPomos}
                      </span>
                      <button
                        type="button"
                        onClick={() => setFormPomos((p) => Math.min(20, p + 1))}
                        className="flex h-7 w-7 items-center justify-center rounded-lg text-[15px] hover:bg-[var(--surface-elevated)]"
                      >
                        +
                      </button>
                    </div>
                  </div>

                  <div>
                    <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                      Custom duration (min)
                    </label>
                    <input
                      type="number"
                      min={1}
                      max={180}
                      value={formDuration}
                      onChange={(e) => setFormDuration(e.target.value)}
                      placeholder="Default"
                      className="h-10 w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3.5 text-[14px] focus:outline-none"
                    />
                  </div>
                </div>
              )}

              {/* Subtasks */}
              <div>
                <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                  Subtasks
                </label>
                <div className="space-y-1.5">
                  {formSubtasks.map((sub) => (
                    <div
                      key={sub.id}
                      className="flex items-center justify-between rounded-lg border border-[var(--border)] bg-[var(--surface)] px-3 py-2 text-[13px]"
                    >
                      <span className="truncate">{sub.title}</span>
                      <button
                        type="button"
                        onClick={() =>
                          setFormSubtasks((prev) =>
                            prev.filter((s) => s.id !== sub.id),
                          )
                        }
                        className="text-[var(--fg-muted)] hover:text-[#ef4444]"
                      >
                        <X className="h-4 w-4" />
                      </button>
                    </div>
                  ))}
                  <div className="flex gap-2">
                    <input
                      value={newSubtaskText}
                      onChange={(e) => setNewSubtaskText(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          e.preventDefault();
                          const t = newSubtaskText.trim();
                          if (!t) return;
                          setFormSubtasks((prev) => [
                            ...prev,
                            {
                              id: crypto.randomUUID(),
                              title: t,
                              completed: false,
                            },
                          ]);
                          setNewSubtaskText("");
                        }
                      }}
                      placeholder="Add subtask and press Enter"
                      className="h-9 flex-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 text-[14px] focus:border-[var(--fg)] focus:outline-none"
                    />
                    <button
                      type="button"
                      disabled={!newSubtaskText.trim()}
                      onClick={() => {
                        const t = newSubtaskText.trim();
                        if (!t) return;
                        setFormSubtasks((prev) => [
                          ...prev,
                          {
                            id: crypto.randomUUID(),
                            title: t,
                            completed: false,
                          },
                        ]);
                        setNewSubtaskText("");
                      }}
                      className="h-9 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)] disabled:opacity-40"
                    >
                      Add
                    </button>
                  </div>
                </div>
              </div>
            </div>

            <div className="mt-6 flex justify-end gap-2">
              <Dialog.Close className="h-9 rounded-xl border border-[var(--border)] px-4 text-[13px] font-medium text-[var(--fg-muted)] hover:text-[var(--fg)]">
                Cancel
              </Dialog.Close>
              <motion.button
                type="button"
                whileTap={{ scale: 0.97 }}
                disabled={!formTitle.trim()}
                onClick={handleSaveModal}
                className="h-9 rounded-xl bg-[var(--primary)] px-4 text-[13px] font-medium text-[var(--primary-fg)] transition-opacity disabled:opacity-40"
              >
                {editingTask ? "Save changes" : "Create task"}
              </motion.button>
            </div>
          </Dialog.Popup>
        </Dialog.Portal>
      </Dialog.Root>

      {/* Confirm Delete AlertDialog */}
      <AlertDialog.Root
        open={confirmDelete !== null}
        onOpenChange={(open) => {
          if (!open) setConfirmDelete(null);
        }}
      >
        <AlertDialog.Portal>
          <AlertDialog.Backdrop className="fixed inset-0 z-40 bg-black/55 transition-opacity duration-100 ease-out will-change-[opacity] data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
          <AlertDialog.Popup className="fixed top-1/2 left-1/2 z-50 w-full max-w-sm -translate-x-1/2 -translate-y-1/2 transform-gpu rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-6 text-[var(--fg)] shadow-lg outline-none will-change-[transform,opacity] [contain:layout_paint] transition-[opacity,transform] duration-100 ease-out data-[starting-style]:scale-[0.98] data-[starting-style]:opacity-0 data-[ending-style]:scale-[0.98] data-[ending-style]:opacity-0">
            <AlertDialog.Title className="text-[16px] font-medium">
              Delete {confirmDelete?.kind === "project" ? "category" : "task"}?
            </AlertDialog.Title>
            <AlertDialog.Description className="mt-2 text-[13px] leading-relaxed text-[var(--fg-muted)]">
              {confirmDelete?.kind === "project"
                ? `"${confirmDelete.label}" will be removed. Tasks in this category will remain uncategorized.`
                : `"${confirmDelete?.label}" will be removed and synced across your devices.`}
            </AlertDialog.Description>
            <div className="mt-6 flex justify-end gap-2">
              <AlertDialog.Close className="h-9 rounded-xl border border-[var(--border)] px-4 text-[13px] font-medium text-[var(--fg-muted)] hover:text-[var(--fg)]">
                Cancel
              </AlertDialog.Close>
              <motion.button
                whileTap={{ scale: 0.97 }}
                onClick={async () => {
                  if (!confirmDelete) return;
                  if (confirmDelete.kind === "project") {
                    if (selectedProjectId === confirmDelete.id) {
                      setSelectedProjectId(null);
                    }
                    await onDeleteProject(confirmDelete.id);
                  } else {
                    await onDeleteTask(confirmDelete.id);
                  }
                  setConfirmDelete(null);
                }}
                className="h-9 rounded-xl bg-[#ef4444] px-4 text-[13px] font-medium text-white"
              >
                Delete
              </motion.button>
            </div>
          </AlertDialog.Popup>
        </AlertDialog.Portal>
      </AlertDialog.Root>
    </div>
  );
});
