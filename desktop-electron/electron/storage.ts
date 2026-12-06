import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import type {
  DesktopSettings,
  ProjectItem,
  SessionItem,
  SyncStateItem,
  TaskItem,
} from "../src/types";

export const DEFAULT_SETTINGS: DesktopSettings = {
  workDuration: 25,
  shortBreakDuration: 5,
  longBreakDuration: 15,
  autoStartBreaks: false,
  autoStartPomodoros: false,
  longBreakInterval: 4,
  strictMode: false,
  soundscape: "none",
  soundVolume: 0.6,
  isDarkTheme: true,
  alwaysOnTop: false,
  launchAtStartup: false,
  taskRemindersEnabled: true,
  dailyGoalHours: 4,
  updatedAt: 0,
};

export const DEFAULT_SYNC_STATE: SyncStateItem = {
  cloudSyncEnabled: false,
  cloudDirty: false,
  cloudLastServerRev: 0,
  cloudDatasetEpoch: 0,
  cloudPendingReplace: false,
};

export function resolveDataDir(): string {
  if (process.platform === "win32") {
    const appData =
      process.env.APPDATA || path.join(os.homedir(), "AppData", "Roaming");
    return path.join(appData, "Focus");
  }
  if (process.platform === "darwin") {
    return path.join(os.homedir(), "Library", "Application Support", "Focus");
  }
  const xdg = process.env.XDG_DATA_HOME;
  if (xdg) return path.join(xdg, "focus");
  return path.join(os.homedir(), ".local", "share", "focus");
}

function readJson<T>(filePath: string, fallback: T): T {
  try {
    if (!fs.existsSync(filePath)) return fallback;
    const raw = fs.readFileSync(filePath, "utf8");
    const parsed = JSON.parse(raw);
    return parsed ?? fallback;
  } catch {
    return fallback;
  }
}

function writeJsonAtomic(filePath: string, data: unknown): void {
  const dir = path.dirname(filePath);
  if (!fs.existsSync(dir)) {
    fs.mkdirSync(dir, { recursive: true });
  }
  const tmp = `${filePath}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(data, null, 2), "utf8");
  fs.renameSync(tmp, filePath);
}

export class FocusStorage {
  public readonly dataDir: string;
  public tasks: TaskItem[] = [];
  public projects: ProjectItem[] = [];
  public sessions: SessionItem[] = [];
  public settings: DesktopSettings = { ...DEFAULT_SETTINGS };
  public syncState: SyncStateItem = { ...DEFAULT_SYNC_STATE };

  constructor(dir = resolveDataDir()) {
    this.dataDir = dir;
    if (!fs.existsSync(this.dataDir)) {
      fs.mkdirSync(this.dataDir, { recursive: true });
    }
    this.loadAll();
  }

  public loadAll(): void {
    this.tasks = readJson<TaskItem[]>(
      path.join(this.dataDir, "tasks.json"),
      [],
    );
    this.projects = readJson<ProjectItem[]>(
      path.join(this.dataDir, "projects.json"),
      [],
    );
    this.sessions = readJson<SessionItem[]>(
      path.join(this.dataDir, "sessions.json"),
      [],
    );
    const loadedSettings = readJson<Partial<DesktopSettings>>(
      path.join(this.dataDir, "settings.json"),
      {},
    );
    this.settings = { ...DEFAULT_SETTINGS, ...loadedSettings };
    const loadedSync = readJson<Partial<SyncStateItem>>(
      path.join(this.dataDir, "sync_state.json"),
      {},
    );
    this.syncState = { ...DEFAULT_SYNC_STATE, ...loadedSync };
  }

  public saveTasks(tasks: TaskItem[]): void {
    this.tasks = tasks;
    writeJsonAtomic(path.join(this.dataDir, "tasks.json"), tasks);
  }

  public saveProjects(projects: ProjectItem[]): void {
    this.projects = projects;
    writeJsonAtomic(path.join(this.dataDir, "projects.json"), projects);
  }

  public saveSessions(sessions: SessionItem[]): void {
    this.sessions = sessions;
    writeJsonAtomic(path.join(this.dataDir, "sessions.json"), sessions);
  }

  public saveSettings(settings: DesktopSettings): void {
    this.settings = settings;
    writeJsonAtomic(path.join(this.dataDir, "settings.json"), settings);
  }

  public saveSyncState(syncState: SyncStateItem): void {
    this.syncState = syncState;
    writeJsonAtomic(path.join(this.dataDir, "sync_state.json"), syncState);
  }

  public exportBackupJson(): string {
    return JSON.stringify(
      {
        version: 1,
        exportedAt: Date.now(),
        tasks: this.tasks,
        projects: this.projects,
        sessions: this.sessions,
        settings: this.settings,
      },
      null,
      2,
    );
  }

  public importBackupJson(raw: string): void {
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object") {
      throw new Error("Invalid backup file format");
    }
    const tasks: TaskItem[] = Array.isArray(parsed.tasks) ? parsed.tasks : [];
    const projects: ProjectItem[] = Array.isArray(parsed.projects)
      ? parsed.projects
      : [];
    const sessions: SessionItem[] = Array.isArray(parsed.sessions)
      ? parsed.sessions
      : [];
    const settings: DesktopSettings = {
      ...DEFAULT_SETTINGS,
      ...this.settings,
      ...(parsed.settings && typeof parsed.settings === "object"
        ? parsed.settings
        : {}),
      updatedAt: Date.now(),
    };
    this.saveTasks(tasks);
    this.saveProjects(projects);
    this.saveSessions(sessions);
    this.saveSettings(settings);
  }

  public performDailyRolloverIfNeeded(): {
    changed: boolean;
    deletedIds: string[];
  } {
    const todayStr = localDateStr(new Date());
    const rolloverPath = path.join(this.dataDir, "rollover.json");
    const state = readJson<{ lastRolloverDate?: string | null }>(
      rolloverPath,
      {},
    );
    if (state.lastRolloverDate === todayStr) {
      return { changed: false, deletedIds: [] };
    }

    const now = Date.now();
    const todayDow = new Date().getDay(); // 0=Sun, 1=Mon..6=Sat
    let changed = false;
    const deletedIds: string[] = [];

    const nextTasks = this.tasks.map((task) => {
      if (task.isDeleted) return task;
      const sched = (task.scheduleType || "").toLowerCase();

      if (task.completed) {
        const compDate =
          task.updatedAt > 0 ? localDateStr(new Date(task.updatedAt)) : null;
        if (compDate === todayStr) return task;

        if (sched === "today") {
          changed = true;
          deletedIds.push(task.id);
          return { ...task, isDeleted: true, updatedAt: now };
        }

        const weeklyDays = (task.weeklyDaysCsv || "")
          .split(",")
          .map((s) => parseInt(s.trim(), 10))
          .filter((n) => !Number.isNaN(n));
        const matchesWeekly =
          todayDow === 0
            ? weeklyDays.includes(0) || weeklyDays.includes(7)
            : weeklyDays.includes(todayDow);
        const shouldRollover =
          sched === "daily" || (sched === "weekly" && matchesWeekly);

        if (shouldRollover) {
          changed = true;
          const { json } = uncheckSubtasksJson(task.subtasksJson);
          return {
            ...task,
            completed: false,
            completedPomos: 0,
            subtasksJson: json,
            updatedAt: now,
          };
        }
        return task;
      } else {
        const { changed: subsChanged, json } = uncheckSubtasksJson(
          task.subtasksJson,
        );
        if (task.completedPomos > 0 || subsChanged) {
          changed = true;
          return {
            ...task,
            completedPomos: 0,
            subtasksJson: json,
            updatedAt: now,
          };
        }
        return task;
      }
    });

    if (changed) {
      this.saveTasks(nextTasks);
    }
    writeJsonAtomic(rolloverPath, { lastRolloverDate: todayStr });
    return { changed, deletedIds };
  }
}

function localDateStr(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function uncheckSubtasksJson(raw: string): { changed: boolean; json: string } {
  if (!raw || raw === "[]") return { changed: false, json: raw || "[]" };
  try {
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return { changed: false, json: raw };
    let changed = false;
    const next = parsed.map((item) => {
      if (item && typeof item === "object" && item.completed) {
        changed = true;
        return { ...item, completed: false };
      }
      return item;
    });
    return { changed, json: changed ? JSON.stringify(next) : raw };
  } catch {
    return { changed: false, json: raw };
  }
}
