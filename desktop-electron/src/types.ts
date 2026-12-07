export type TimerModeKey = "work" | "short_break" | "long_break";
export type TaskFilterTab = "today" | "planned" | "done" | "all";
export type TaskPriority = "high" | "medium" | "low";
export type ScheduleType = "today" | "daily" | "weekly" | "date" | "none";

export interface SubtaskItem {
  id: string;
  title: string;
  completed: boolean;
}

export interface TaskItem {
  id: string;
  title: string;
  projectId?: string | null;
  completed: boolean;
  estimatedPomos: number;
  completedPomos: number;
  priority: string;
  scheduleType: string;
  scheduledDate?: string | null;
  weeklyDaysCsv?: string | null;
  subtasksJson: string;
  createdAt: number;
  durationMinutes?: number | null;
  reminderTime?: string | null;
  updatedAt: number;
  isDeleted: boolean;
}

export interface ProjectItem {
  id: string;
  name: string;
  color: string;
  icon: string;
  pomodoros: number;
  updatedAt: number;
  isDeleted: boolean;
}

export interface SessionItem {
  id: string;
  duration: number;
  dateStr: string;
  completedAt: number;
  projectId?: string | null;
}

export interface DesktopSettings {
  workDuration: number;
  shortBreakDuration: number;
  longBreakDuration: number;
  autoStartBreaks: boolean;
  autoStartPomodoros: boolean;
  longBreakInterval: number;
  strictMode: boolean;
  soundscape: string;
  soundVolume: number;
  isDarkTheme: boolean;
  alwaysOnTop: boolean;
  launchAtStartup?: boolean;
  taskRemindersEnabled?: boolean;
  dailyGoalHours: number;
  updatedAt: number;
}

export interface TaskReminderEvent {
  taskId: string;
  title: string;
  categoryName?: string | null;
  isFocusTask: boolean;
  reminderTime: string;
  isSnoozed?: boolean;
}

export interface SyncStateItem {
  pairedDeviceName?: string | null;
  pairedDeviceId?: string | null;
  pairedClientIp?: string | null;
  lastSyncTime?: number | null;
  cloudServerUrl?: string | null;
  cloudApiToken?: string | null;
  cloudSyncEnabled: boolean;
  cloudDirty: boolean;
  cloudLastSyncTime?: number | null;
  cloudLastServerRev: number;
  cloudDatasetEpoch: number;
  cloudPendingReplace: boolean;
}

export interface TimerSnapshot {
  mode: TimerModeKey;
  timeLeft: number;
  totalSecs: number;
  isRunning: boolean;
  cycleCount: number;
  activeTaskId?: string | null;
  activeTaskTitle?: string | null;
}

export interface UpdateInfoDto {
  versionName: string;
  releaseName: string;
  changelog: string;
  downloadUrl: string;
  htmlUrl: string;
}

export interface UpdateCheckPayload {
  currentVersion: string;
  update?: UpdateInfoDto | null;
}

export interface BootstrapPayload {
  timer: TimerSnapshot;
  settings: DesktopSettings;
  tasks: TaskItem[];
  projects: ProjectItem[];
  sessions: SessionItem[];
  syncState: SyncStateItem;
  cloudStatus: string;
  lanPairingUri: string;
  lanIp: string;
  deviceName: string;
  appVersion: string;
  miniVisible: boolean;
}

export interface TaskInput {
  title: string;
  projectId?: string | null;
  estimatedPomos: number;
  priority: string;
  scheduleType: string;
  scheduledDate?: string | null;
  weeklyDaysCsv?: string | null;
  subtasksJson: string;
  durationMinutes?: number | null;
  reminderTime?: string | null;
}

export const CATEGORY_COLORS = [
  "#171513",
  "#C86D1E",
  "#2D6A4F",
  "#B84A32",
  "#2B5B84",
  "#6C466E",
  "#7A5C38",
  "#6E6A63",
];

export const WEEKDAY_LABELS = [
  { num: 1, short: "Mon" },
  { num: 2, short: "Tue" },
  { num: 3, short: "Wed" },
  { num: 4, short: "Thu" },
  { num: 5, short: "Fri" },
  { num: 6, short: "Sat" },
  { num: 7, short: "Sun" },
];

export function parseSubtasks(json: string | undefined | null): SubtaskItem[] {
  if (!json || !json.trim() || json.trim() === "[]") return [];
  try {
    const parsed = JSON.parse(json);
    if (!Array.isArray(parsed)) return [];
    return parsed.map((item, idx) =>
      typeof item === "string"
        ? { id: `sub-${idx}`, title: item, completed: false }
        : {
            id: String(item.id ?? `sub-${idx}`),
            title: String(item.title ?? ""),
            completed: Boolean(item.completed),
          },
    );
  } catch {
    return [];
  }
}

export function getTodayIso(): string {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

/**
 * Exact parity with Desktop `classify_task_schedule` & Android `TasksScreen.kt`:
 * returns whether an uncompleted task belongs in Today and/or Planned.
 */
export function classifyTaskSchedule(
  task: TaskItem,
  todayIso: string,
): { inToday: boolean; inPlanned: boolean } {
  const st = (task.scheduleType || "today").trim().toLowerCase();
  const date = (task.scheduledDate || "").trim();

  if (st === "daily") {
    return { inToday: true, inPlanned: true };
  }
  if (st === "weekly") {
    const jsDay = new Date().getDay(); // 0=Sun..6=Sat
    const isoDay = jsDay === 0 ? 7 : jsDay; // 1=Mon..7=Sun
    const days = (task.weeklyDaysCsv || "")
      .split(",")
      .map((s) => parseInt(s.trim(), 10))
      .filter((n) => !Number.isNaN(n));
    return { inToday: days.includes(isoDay), inPlanned: true };
  }
  if (st === "date" || st === "specific_date" || st === "planned") {
    if (!date) return { inToday: false, inPlanned: true };
    if (date <= todayIso) return { inToday: true, inPlanned: false };
    return { inToday: false, inPlanned: true };
  }
  if (st === "none") {
    return { inToday: false, inPlanned: false };
  }
  // "today" or default
  return { inToday: true, inPlanned: false };
}

export function formatScheduleBadge(task: TaskItem): string | null {
  const st = (task.scheduleType || "today").trim().toLowerCase();
  if (st === "daily") return "Daily";
  if (st === "weekly") {
    const days = (task.weeklyDaysCsv || "")
      .split(",")
      .map((s) => parseInt(s.trim(), 10))
      .filter((n) => n >= 1 && n <= 7);
    if (days.length === 0) return "Weekly";
    return days
      .map((d) => WEEKDAY_LABELS.find((w) => w.num === d)?.short ?? "")
      .filter(Boolean)
      .join(", ");
  }
  if (st === "date" || st === "specific_date" || st === "planned") {
    return task.scheduledDate || "Planned";
  }
  if (st === "none") return null;
  return "Today";
}
