import { useMemo, useState } from "react";
import { AlertDialog } from "@base-ui/react/alert-dialog";
import { Dialog } from "@base-ui/react/dialog";
import { AnimatePresence, motion } from "motion/react";
import {
  Calendar,
  Check,
  ChevronDown,
  ChevronRight,
  Clock,
  FolderPlus,
  Pencil,
  Play,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { cn } from "../lib/utils";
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

interface TasksTabProps {
  tasks: TaskItem[];
  projects: ProjectItem[];
  activeTaskId?: string | null;
  onCreateTask: (input: TaskInput) => Promise<void>;
  onUpdateTask: (id: string, input: TaskInput) => Promise<void>;
  onToggleCompleted: (id: string) => Promise<void>;
  onToggleSubtask: (taskId: string, subtaskId: string) => Promise<void>;
  onDeleteTask: (id: string) => Promise<void>;
  onStartTask: (id: string) => Promise<void>;
  onCreateProject: (name: string, color: string) => Promise<void>;
  onDeleteProject: (id: string) => Promise<void>;
}

const FILTER_TABS: { id: TaskFilterTab; label: string }[] = [
  { id: "today", label: "Today" },
  { id: "planned", label: "Planned" },
  { id: "done", label: "Done" },
  { id: "all", label: "All" },
];

const PRIORITY_DOT: Record<string, string> = {
  high: "bg-[#ef4444]",
  medium: "bg-[#f97316]",
  low: "bg-neutral-400",
};

export function TasksTab({
  tasks,
  projects,
  activeTaskId,
  onCreateTask,
  onUpdateTask,
  onToggleCompleted,
  onToggleSubtask,
  onDeleteTask,
  onStartTask,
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

  // Add Category inline state
  const [addingProject, setAddingProject] = useState(false);
  const [newProjectName, setNewProjectName] = useState("");
  const [newProjectColor, setNewProjectColor] = useState(CATEGORY_COLORS[1]);

  // Task create/edit modal state
  const [modalOpen, setModalOpen] = useState(false);
  const [editingTask, setEditingTask] = useState<TaskItem | null>(null);
  const [formTitle, setFormTitle] = useState("");
  const [formProjectId, setFormProjectId] = useState<string>("");
  const [formSchedule, setFormSchedule] = useState<ScheduleType>("today");
  const [formDate, setFormDate] = useState(getTodayIso());
  const [formWeeklyDays, setFormWeeklyDays] = useState<number[]>([1, 3, 5]);
  const [formPriority, setFormPriority] = useState<TaskPriority>("medium");
  const [formPomos, setFormPomos] = useState(1);
  const [formDuration, setFormDuration] = useState<string>("");
  const [formSubtasks, setFormSubtasks] = useState<SubtaskItem[]>([]);
  const [newSubtaskText, setNewSubtaskText] = useState("");

  // Confirm delete dialog state
  const [confirmDelete, setConfirmDelete] = useState<
    | { kind: "task"; id: string; label: string }
    | { kind: "project"; id: string; label: string }
    | null
  >(null);

  const todayIso = getTodayIso();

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
    setFormPomos(1);
    setFormDuration("");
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
    setFormPomos(Math.max(1, task.estimatedPomos));
    setFormDuration(task.durationMinutes ? String(task.durationMinutes) : "");
    setFormSubtasks(parseSubtasks(task.subtasksJson));
    setNewSubtaskText("");
    setModalOpen(true);
  };

  const handleQuickAdd = async () => {
    const title = quickTitle.trim();
    if (!title) return;
    setQuickTitle("");
    await onCreateTask({
      title,
      projectId: selectedProjectId,
      estimatedPomos: 1,
      priority: "medium",
      scheduleType: filterTab === "planned" ? "daily" : "today",
      scheduledDate: null,
      weeklyDaysCsv: null,
      subtasksJson: "[]",
      durationMinutes: null,
    });
  };

  const handleSaveModal = async () => {
    const title = formTitle.trim();
    if (!title) return;
    const durNum = parseInt(formDuration, 10);
    const input: TaskInput = {
      title,
      projectId: formProjectId || null,
      estimatedPomos: Math.max(1, formPomos),
      priority: formPriority,
      scheduleType: formSchedule,
      scheduledDate: formSchedule === "date" ? formDate || todayIso : null,
      weeklyDaysCsv:
        formSchedule === "weekly"
          ? [...formWeeklyDays].sort((a, b) => a - b).join(",")
          : null,
      subtasksJson: JSON.stringify(formSubtasks),
      durationMinutes: !Number.isNaN(durNum) && durNum > 0 ? durNum : null,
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

  return (
    <div className="flex h-full w-full gap-5 overflow-hidden">
      {/* Left Sidebar: Views + Categories */}
      <aside className="flex w-56 shrink-0 flex-col gap-5 overflow-y-auto pr-1">
        {/* Views */}
        <div className="space-y-1">
          <div className="px-2.5 pb-1 text-[11px] font-medium text-[var(--fg-muted)]">
            Views
          </div>
          {FILTER_TABS.map((tab) => {
            const active = filterTab === tab.id;
            return (
              <button
                key={tab.id}
                onClick={() => setFilterTab(tab.id)}
                className={cn(
                  "relative flex w-full items-center justify-between rounded-xl px-2.5 py-2 text-xs font-medium transition-colors",
                  active
                    ? "text-[var(--primary-fg)]"
                    : "text-[var(--fg-muted)] hover:bg-[var(--surface)] hover:text-[var(--fg)]",
                )}
              >
                {active && (
                  <motion.span
                    layoutId="tasks-sidebar-pill"
                    transition={SPRING}
                    className="absolute inset-0 -z-10 rounded-xl bg-[var(--primary)]"
                  />
                )}
                <span>{tab.label}</span>
                <span
                  className={cn(
                    "tabular-nums text-[11px]",
                    active ? "opacity-80" : "opacity-60",
                  )}
                >
                  {counts[tab.id]}
                </span>
              </button>
            );
          })}
        </div>

        {/* Categories */}
        <div className="flex flex-1 flex-col space-y-1">
          <div className="flex items-center justify-between px-2.5 pb-1">
            <span className="text-[11px] font-medium text-[var(--fg-muted)]">
              Categories
            </span>
            <motion.button
              whileHover={{ scale: 1.08 }}
              whileTap={{ scale: 0.92 }}
              onClick={() => setAddingProject((v) => !v)}
              title="Add category"
              className="flex h-5 w-5 items-center justify-center rounded-md text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface)] hover:text-[var(--fg)]"
            >
              <FolderPlus className="h-3.5 w-3.5" />
            </motion.button>
          </div>

          <button
            onClick={() => setSelectedProjectId(null)}
            className={cn(
              "flex w-full items-center justify-between rounded-xl px-2.5 py-2 text-xs font-medium transition-colors",
              selectedProjectId === null
                ? "bg-[var(--surface-elevated)] text-[var(--fg)]"
                : "text-[var(--fg-muted)] hover:bg-[var(--surface)] hover:text-[var(--fg)]",
            )}
          >
            <span>All categories</span>
          </button>

          <AnimatePresence initial={false}>
            {activeProjects.map((p) => {
              const selected = selectedProjectId === p.id;
              return (
                <motion.div
                  key={p.id}
                  layout
                  initial={{ opacity: 0, y: 4 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, height: 0 }}
                  className={cn(
                    "group flex items-center justify-between rounded-xl px-2.5 py-2 text-xs transition-colors",
                    selected
                      ? "bg-[var(--surface-elevated)] font-medium text-[var(--fg)]"
                      : "text-[var(--fg-muted)] hover:bg-[var(--surface)] hover:text-[var(--fg)]",
                  )}
                >
                  <button
                    onClick={() =>
                      setSelectedProjectId(selected ? null : p.id)
                    }
                    className="flex min-w-0 flex-1 items-center gap-2 text-left"
                  >
                    <span
                      className="h-2.5 w-2.5 shrink-0 rounded-full"
                      style={{ backgroundColor: p.color }}
                    />
                    <span className="truncate">{p.name}</span>
                  </button>
                  <div className="flex items-center gap-1">
                    <span className="tabular-nums text-[11px] opacity-60 group-hover:hidden">
                      {projectCounts.get(p.id) ?? 0}
                    </span>
                    <button
                      onClick={() =>
                        setConfirmDelete({
                          kind: "project",
                          id: p.id,
                          label: p.name,
                        })
                      }
                      title="Delete category"
                      className="hidden h-5 w-5 items-center justify-center rounded-md text-[var(--fg-muted)] hover:bg-[var(--bg)] hover:text-[#ef4444] group-hover:flex"
                    >
                      <Trash2 className="h-3 w-3" />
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
                className="overflow-hidden pt-1"
              >
                <div className="space-y-2 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-2.5">
                  <input
                    value={newProjectName}
                    onChange={(e) => setNewProjectName(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") handleAddProject();
                      if (e.key === "Escape") setAddingProject(false);
                    }}
                    placeholder="Category name..."
                    autoFocus
                    className="w-full rounded-lg border border-[var(--border)] bg-[var(--bg)] px-2.5 py-1.5 text-xs text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:outline-none"
                  />
                  <div className="flex flex-wrap gap-1.5">
                    {CATEGORY_COLORS.map((hex) => (
                      <button
                        key={hex}
                        onClick={() => setNewProjectColor(hex)}
                        className={cn(
                          "h-4 w-4 rounded-full transition-transform",
                          newProjectColor === hex
                            ? "scale-115 ring-2 ring-[var(--fg)] ring-offset-1 ring-offset-[var(--surface)]"
                            : "opacity-75 hover:opacity-100",
                        )}
                        style={{ backgroundColor: hex }}
                      />
                    ))}
                  </div>
                  <div className="flex justify-end gap-1.5">
                    <button
                      onClick={() => setAddingProject(false)}
                      className="rounded-lg px-2 py-1 text-[11px] text-[var(--fg-muted)] hover:text-[var(--fg)]"
                    >
                      Cancel
                    </button>
                    <button
                      onClick={handleAddProject}
                      className="rounded-lg bg-[var(--primary)] px-2.5 py-1 text-[11px] font-medium text-[var(--primary-fg)]"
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

      {/* Right Main Column: Quick Add + Search + Task List */}
      <section className="flex min-w-0 flex-1 flex-col gap-3 overflow-hidden">
        {/* Quick Add & Search Row */}
        <div className="flex items-center gap-2">
          <div className="flex flex-1 items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1.5 pl-3">
            <Plus className="h-4 w-4 shrink-0 text-[var(--fg-muted)]" />
            <input
              value={quickTitle}
              onChange={(e) => setQuickTitle(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") handleQuickAdd();
              }}
              placeholder="Add a task and press Enter..."
              className="w-full bg-transparent text-xs text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:outline-none"
            />
            <motion.button
              whileTap={{ scale: 0.95 }}
              onClick={() => openCreateModal(quickTitle)}
              className="shrink-0 rounded-lg border border-[var(--border)] bg-[var(--bg)] px-2.5 py-1 text-[11px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)]"
            >
              Details
            </motion.button>
            <motion.button
              whileTap={{ scale: 0.95 }}
              onClick={handleQuickAdd}
              className="shrink-0 rounded-lg bg-[var(--primary)] px-3 py-1 text-[11px] font-medium text-[var(--primary-fg)]"
            >
              Add
            </motion.button>
          </div>

          <div className="flex w-48 items-center gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-2">
            <Search className="h-3.5 w-3.5 shrink-0 text-[var(--fg-muted)]" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search..."
              className="w-full bg-transparent text-xs text-[var(--fg)] placeholder:text-[var(--fg-muted)] focus:outline-none"
            />
            <AnimatePresence>
              {search && (
                <motion.button
                  initial={{ opacity: 0, scale: 0.8 }}
                  animate={{ opacity: 1, scale: 1 }}
                  exit={{ opacity: 0, scale: 0.8 }}
                  onClick={() => setSearch("")}
                  className="text-[var(--fg-muted)] hover:text-[var(--fg)]"
                >
                  <X className="h-3 w-3" />
                </motion.button>
              )}
            </AnimatePresence>
          </div>
        </div>

        {/* Task List */}
        <div className="flex-1 space-y-1.5 overflow-y-auto pr-1">
          {visibleTasks.length === 0 ? (
            <div className="flex h-56 flex-col items-center justify-center rounded-2xl border border-dashed border-[var(--border)] text-center">
              <p className="text-sm font-medium text-[var(--fg)]">
                No tasks here
              </p>
              <p className="mt-1 text-xs text-[var(--fg-muted)]">
                Type above to quick-add a task or click Details for schedule &
                subtasks.
              </p>
            </div>
          ) : (
            <AnimatePresence initial={false}>
              {visibleTasks.map((task) => {
                const proj = task.projectId
                  ? projectMap.get(task.projectId)
                  : undefined;
                const subtasks = parseSubtasks(task.subtasksJson);
                const expanded = expandedTaskIds.has(task.id);
                const scheduleBadge = formatScheduleBadge(task);
                const isActive = task.id === activeTaskId;

                return (
                  <motion.div
                    key={task.id}
                    layout
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, scale: 0.98 }}
                    transition={{ duration: 0.16 }}
                    className={cn(
                      "group rounded-2xl border bg-[var(--surface)] px-3.5 py-2.5 transition-colors hover:bg-[var(--surface-elevated)]/60",
                      isActive
                        ? "border-[var(--fg)]/40"
                        : "border-[var(--border)]",
                    )}
                  >
                    <div className="flex items-center gap-3">
                      {/* Tactile Checkbox */}
                      <motion.button
                        whileTap={{ scale: 0.85 }}
                        onClick={() => onToggleCompleted(task.id)}
                        aria-label="Toggle completed"
                        className={cn(
                          "flex h-4.5 w-4.5 shrink-0 items-center justify-center rounded-[6px] border transition-colors",
                          task.completed
                            ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                            : "border-[var(--border)] bg-[var(--bg)] hover:border-[var(--fg-muted)]",
                        )}
                      >
                        {task.completed && (
                          <Check className="h-3 w-3 stroke-[2.5]" />
                        )}
                      </motion.button>

                      {/* Main Content */}
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <span
                            className={cn(
                              "h-1.5 w-1.5 shrink-0 rounded-full",
                              PRIORITY_DOT[task.priority.toLowerCase()] ??
                                PRIORITY_DOT.medium,
                            )}
                          />
                          <span
                            className={cn(
                              "truncate text-xs font-medium transition-opacity",
                              task.completed
                                ? "text-[var(--fg-muted)] line-through opacity-70"
                                : "text-[var(--fg)]",
                            )}
                          >
                            {task.title}
                          </span>
                          {isActive && (
                            <span className="rounded-md bg-[var(--accent-orange)]/15 px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-orange)]">
                              Active
                            </span>
                          )}
                        </div>

                        <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-[var(--fg-muted)]">
                          {proj && (
                            <span className="inline-flex items-center gap-1 rounded-md border border-[var(--border)] bg-[var(--bg)] px-1.5 py-0.5 text-[10px]">
                              <span
                                className="h-1.5 w-1.5 rounded-full"
                                style={{ backgroundColor: proj.color }}
                              />
                              {proj.name}
                            </span>
                          )}
                          {scheduleBadge && (
                            <span className="inline-flex items-center gap-1 text-[10px]">
                              <Calendar className="h-3 w-3 opacity-70" />
                              {scheduleBadge}
                            </span>
                          )}
                          <span className="tabular-nums text-[10px]">
                            {task.completedPomos}/{task.estimatedPomos} pomos
                          </span>
                          {task.durationMinutes && (
                            <span className="inline-flex items-center gap-0.5 tabular-nums text-[10px]">
                              <Clock className="h-3 w-3 opacity-70" />
                              {task.durationMinutes}m
                            </span>
                          )}
                          {subtasks.length > 0 && (
                            <button
                              onClick={() => toggleExpand(task.id)}
                              className="inline-flex items-center gap-0.5 text-[10px] hover:text-[var(--fg)]"
                            >
                              {expanded ? (
                                <ChevronDown className="h-3 w-3" />
                              ) : (
                                <ChevronRight className="h-3 w-3" />
                              )}
                              {subtasks.filter((s) => s.completed).length}/
                              {subtasks.length} subtasks
                            </button>
                          )}
                        </div>
                      </div>

                      {/* Row Actions */}
                      <div className="flex items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100">
                        {!task.completed && (
                          <motion.button
                            whileTap={{ scale: 0.9 }}
                            onClick={() => onStartTask(task.id)}
                            title="Start Focus on this task"
                            className="flex h-7 w-7 items-center justify-center rounded-lg bg-[var(--primary)] text-[var(--primary-fg)]"
                          >
                            <Play className="ml-0.5 h-3 w-3 fill-current" />
                          </motion.button>
                        )}
                        <motion.button
                          whileTap={{ scale: 0.9 }}
                          onClick={() => openEditModal(task)}
                          title="Edit task"
                          className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[var(--fg-muted)] hover:text-[var(--fg)]"
                        >
                          <Pencil className="h-3 w-3" />
                        </motion.button>
                        <motion.button
                          whileTap={{ scale: 0.9 }}
                          onClick={() =>
                            setConfirmDelete({
                              kind: "task",
                              id: task.id,
                              label: task.title,
                            })
                          }
                          title="Delete task"
                          className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[var(--fg-muted)] hover:text-[#ef4444]"
                        >
                          <Trash2 className="h-3 w-3" />
                        </motion.button>
                      </div>
                    </div>

                    {/* Expandable Subtasks */}
                    <AnimatePresence>
                      {expanded && subtasks.length > 0 && (
                        <motion.div
                          initial={{ opacity: 0, height: 0 }}
                          animate={{ opacity: 1, height: "auto" }}
                          exit={{ opacity: 0, height: 0 }}
                          className="overflow-hidden"
                        >
                          <div className="mt-2.5 ml-7 space-y-1 border-t border-[var(--border)] pt-2">
                            {subtasks.map((sub) => (
                              <button
                                key={sub.id}
                                onClick={() => onToggleSubtask(task.id, sub.id)}
                                className="flex w-full items-center gap-2 rounded-lg px-2 py-1 text-left text-xs hover:bg-[var(--bg)]"
                              >
                                <span
                                  className={cn(
                                    "flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-[4px] border",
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
                  </motion.div>
                );
              })}
            </AnimatePresence>
          )}
        </div>
      </section>

      {/* Task Create / Edit Modal (Base UI Dialog) */}
      <Dialog.Root open={modalOpen} onOpenChange={setModalOpen}>
        <Dialog.Portal>
          <Dialog.Backdrop className="fixed inset-0 z-40 bg-black/50 backdrop-blur-xs transition-opacity duration-150 data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
          <Dialog.Popup className="fixed top-1/2 left-1/2 z-50 w-full max-w-md -translate-x-1/2 -translate-y-1/2 rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-5 text-[var(--fg)] shadow-2xl outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
            <div className="mb-4 flex items-center justify-between">
              <Dialog.Title className="text-sm font-semibold">
                {editingTask ? "Edit task" : "New task"}
              </Dialog.Title>
              <Dialog.Close className="rounded-lg p-1 text-[var(--fg-muted)] hover:bg-[var(--surface)] hover:text-[var(--fg)]">
                <X className="h-4 w-4" />
              </Dialog.Close>
            </div>

            <div className="space-y-3.5 text-xs">
              <div>
                <label className="mb-1 block text-[11px] text-[var(--fg-muted)]">
                  Title
                </label>
                <input
                  value={formTitle}
                  onChange={(e) => setFormTitle(e.target.value)}
                  placeholder="What are you focusing on?"
                  autoFocus
                  className="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-2 text-xs focus:border-[var(--fg)] focus:outline-none"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--fg-muted)]">
                    Category
                  </label>
                  <select
                    value={formProjectId}
                    onChange={(e) => setFormProjectId(e.target.value)}
                    className="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 py-2 text-xs focus:outline-none"
                  >
                    <option value="">No category</option>
                    {activeProjects.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name}
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label className="mb-1 block text-[11px] text-[var(--fg-muted)]">
                    Priority
                  </label>
                  <div className="grid grid-cols-3 gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
                    {(["low", "medium", "high"] as TaskPriority[]).map((p) => (
                      <button
                        key={p}
                        type="button"
                        onClick={() => setFormPriority(p)}
                        className={cn(
                          "rounded-lg py-1 text-[11px] font-medium capitalize transition-colors",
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
              </div>

              {/* Schedule */}
              <div>
                <label className="mb-1 block text-[11px] text-[var(--fg-muted)]">
                  Schedule
                </label>
                <div className="grid grid-cols-5 gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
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
                        "rounded-lg py-1 text-[11px] font-medium transition-colors",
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
                  <input
                    type="date"
                    value={formDate}
                    onChange={(e) => setFormDate(e.target.value)}
                    className="mt-2 w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1.5 text-xs focus:outline-none"
                  />
                )}

                {formSchedule === "weekly" && (
                  <div className="mt-2 flex gap-1">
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
                            "flex-1 rounded-lg border py-1 text-[11px] font-medium transition-colors",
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

              {/* Pomos + Custom Duration */}
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--fg-muted)]">
                    Estimated pomos
                  </label>
                  <div className="flex items-center justify-between rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2 py-1">
                    <button
                      type="button"
                      onClick={() => setFormPomos((p) => Math.max(1, p - 1))}
                      className="flex h-6 w-6 items-center justify-center rounded-lg hover:bg-[var(--surface-elevated)]"
                    >
                      −
                    </button>
                    <span className="tabular-nums font-semibold">
                      {formPomos}
                    </span>
                    <button
                      type="button"
                      onClick={() => setFormPomos((p) => Math.min(20, p + 1))}
                      className="flex h-6 w-6 items-center justify-center rounded-lg hover:bg-[var(--surface-elevated)]"
                    >
                      +
                    </button>
                  </div>
                </div>

                <div>
                  <label className="mb-1 block text-[11px] text-[var(--fg-muted)]">
                    Custom duration (min)
                  </label>
                  <input
                    type="number"
                    min={1}
                    max={180}
                    value={formDuration}
                    onChange={(e) => setFormDuration(e.target.value)}
                    placeholder="Default"
                    className="w-full rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1.5 text-xs focus:outline-none"
                  />
                </div>
              </div>

              {/* Subtasks */}
              <div>
                <label className="mb-1 block text-[11px] text-[var(--fg-muted)]">
                  Subtasks
                </label>
                <div className="space-y-1.5">
                  {formSubtasks.map((sub) => (
                    <div
                      key={sub.id}
                      className="flex items-center justify-between rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1.5"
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
                        <X className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))}
                  <div className="flex gap-1.5">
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
                      placeholder="Add subtask and press Enter..."
                      className="flex-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3 py-1.5 text-xs focus:outline-none"
                    />
                    <button
                      type="button"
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
                      className="rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2.5 text-xs hover:bg-[var(--surface-elevated)]"
                    >
                      Add
                    </button>
                  </div>
                </div>
              </div>
            </div>

            <div className="mt-5 flex justify-end gap-2">
              <Dialog.Close className="rounded-xl border border-[var(--border)] px-3.5 py-2 text-xs font-medium text-[var(--fg-muted)] hover:text-[var(--fg)]">
                Cancel
              </Dialog.Close>
              <motion.button
                whileTap={{ scale: 0.96 }}
                onClick={handleSaveModal}
                className="rounded-xl bg-[var(--primary)] px-4 py-2 text-xs font-semibold text-[var(--primary-fg)]"
              >
                {editingTask ? "Save changes" : "Create task"}
              </motion.button>
            </div>
          </Dialog.Popup>
        </Dialog.Portal>
      </Dialog.Root>

      {/* Confirm Delete AlertDialog (Base UI) */}
      <AlertDialog.Root
        open={confirmDelete !== null}
        onOpenChange={(open) => {
          if (!open) setConfirmDelete(null);
        }}
      >
        <AlertDialog.Portal>
          <AlertDialog.Backdrop className="fixed inset-0 z-40 bg-black/50 backdrop-blur-xs transition-opacity duration-150 data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
          <AlertDialog.Popup className="fixed top-1/2 left-1/2 z-50 w-full max-w-sm -translate-x-1/2 -translate-y-1/2 rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-5 text-[var(--fg)] shadow-2xl outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
            <AlertDialog.Title className="text-sm font-semibold">
              Delete {confirmDelete?.kind === "project" ? "category" : "task"}?
            </AlertDialog.Title>
            <AlertDialog.Description className="mt-1.5 text-xs text-[var(--fg-muted)]">
              {confirmDelete?.kind === "project"
                ? `"${confirmDelete.label}" will be removed. Tasks in this category will remain uncategorized.`
                : `"${confirmDelete?.label}" will be removed and synced across your devices.`}
            </AlertDialog.Description>
            <div className="mt-5 flex justify-end gap-2">
              <AlertDialog.Close className="rounded-xl border border-[var(--border)] px-3.5 py-2 text-xs font-medium text-[var(--fg-muted)] hover:text-[var(--fg)]">
                Cancel
              </AlertDialog.Close>
              <motion.button
                whileTap={{ scale: 0.96 }}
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
                className="rounded-xl bg-[#ef4444] px-4 py-2 text-xs font-semibold text-white"
              >
                Delete
              </motion.button>
            </div>
          </AlertDialog.Popup>
        </AlertDialog.Portal>
      </AlertDialog.Root>
    </div>
  );
}
