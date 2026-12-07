import type {
  BootstrapPayload,
  DesktopSettings,
  TaskInput,
  TaskReminderEvent,
  TimerModeKey,
  TimerSnapshot,
  UpdateCheckPayload,
} from "../types";

export type UnlistenFn = () => void;

interface FocusElectronApi {
  invoke: <T = unknown>(channel: string, args?: unknown) => Promise<T>;
  on: (channel: string, listener: (payload: unknown) => void) => UnlistenFn;
  windowMinimize: () => Promise<void>;
  windowClose: () => Promise<void>;
  openSaveDialog: (defaultPath: string) => Promise<string | null>;
  openImportDialog: () => Promise<string | null>;
  openExternal: (url: string) => Promise<void>;
}

declare global {
  interface Window {
    focusApi?: FocusElectronApi;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.focusApi);
}

function invoke<T>(channel: string, args?: unknown): Promise<T> {
  if (!window.focusApi) {
    return Promise.reject(new Error("Electron focusApi not available"));
  }
  return window.focusApi.invoke<T>(channel, args);
}

function listen<T>(channel: string, cb: (payload: T) => void): UnlistenFn {
  if (!window.focusApi) return () => {};
  return window.focusApi.on(channel, (payload) => cb(payload as T));
}

export async function getBootstrap(): Promise<BootstrapPayload> {
  if (!isTauriRuntime()) {
    return {
      timer: {
        mode: "work",
        timeLeft: 25 * 60,
        totalSecs: 25 * 60,
        isRunning: false,
        cycleCount: 1,
        activeTaskId: null,
        activeTaskTitle: null,
      },
      settings: {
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
        dailyGoalHours: 4,
        updatedAt: Date.now(),
      },
      tasks: [],
      projects: [],
      sessions: [],
      syncState: {
        cloudSyncEnabled: false,
        cloudDirty: false,
        cloudLastServerRev: 0,
        cloudDatasetEpoch: 0,
        cloudPendingReplace: false,
      },
      cloudStatus: "disabled",
      lanPairingUri: "",
      lanIp: "127.0.0.1",
      deviceName: "Focus Desktop",
      appVersion: "1.1.0",
      miniVisible: false,
    };
  }
  return invoke<BootstrapPayload>("get_bootstrap");
}

export const timerToggle = () => invoke<TimerSnapshot>("timer_toggle");
export const timerRestart = () => invoke<TimerSnapshot>("timer_restart");
export const timerSkip = () => invoke<TimerSnapshot>("timer_skip");
export const timerSetMode = (mode: TimerModeKey) =>
  invoke<TimerSnapshot>("timer_set_mode", { mode });
export const timerSelectTask = (taskId: string | null) =>
  invoke<TimerSnapshot>("timer_select_task", { taskId });
export const timerStartTask = (taskId: string) =>
  invoke<TimerSnapshot>("timer_start_task", { taskId });

export const setSoundscape = (soundscape: string) =>
  invoke<DesktopSettings>("set_soundscape", { soundscape });
export const setSoundVolume = (volume: number) =>
  invoke<DesktopSettings>("set_sound_volume", { volume });
export const updateSettings = (settings: DesktopSettings) =>
  invoke<BootstrapPayload>("update_settings", { settings });

export const createTask = (input: TaskInput) =>
  invoke<BootstrapPayload>("create_task", { input });
export const updateTask = (id: string, input: TaskInput) =>
  invoke<BootstrapPayload>("update_task", { id, input });
export const toggleTaskCompleted = (id: string) =>
  invoke<BootstrapPayload>("toggle_task_completed", { id });
export const toggleSubtask = (taskId: string, subtaskId: string) =>
  invoke<BootstrapPayload>("toggle_subtask", { taskId, subtaskId });
export const deleteTask = (id: string) =>
  invoke<BootstrapPayload>("delete_task", { id });
export const snoozeTaskReminder = (taskId: string, minutes = 10) =>
  invoke<void>("snooze_task_reminder", { taskId, minutes });
export const completeTaskFromReminder = (taskId: string) =>
  invoke<BootstrapPayload>("complete_task_from_reminder", { taskId });
export const reminderRunTask = (taskId: string) =>
  invoke<void>("reminder_run_task", { taskId });
export const hideReminderWindow = () => invoke<void>("hide_reminder_window");
export const resizeReminderWindow = (height: number) =>
  invoke<void>("resize_reminder_window", { height });
export const getPendingReminders = () =>
  invoke<TaskReminderEvent[]>("get_pending_reminders");

export const createProject = (name: string, color: string) =>
  invoke<BootstrapPayload>("create_project", { name, color });
export const deleteProject = (id: string) =>
  invoke<BootstrapPayload>("delete_project", { id });

export const saveCloudConfig = (
  url: string,
  token: string,
  enabled: boolean,
) => invoke<BootstrapPayload>("save_cloud_config", { url, token, enabled });
export const testCloudConnection = (url: string, token: string) =>
  invoke<number>("test_cloud_connection", { url, token });
export const cloudSyncNow = () => invoke<BootstrapPayload>("cloud_sync_now");
export const getCloudQrSvg = (url: string, token: string) =>
  invoke<string>("get_cloud_qr_svg", { url, token });
export const getLanQrSvg = () => invoke<string>("get_lan_qr_svg");

export const exportBackupToPath = (path: string) =>
  invoke<void>("export_backup_to_path", { path });
export const importBackupFromPath = (path: string) =>
  invoke<BootstrapPayload>("import_backup_from_path", { path });
export const resetAllData = () => invoke<BootstrapPayload>("reset_all_data");
export const checkForUpdates = () =>
  invoke<UpdateCheckPayload>("check_for_updates");

export async function setDarkTheme(isDark: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("set_dark_theme", { isDark });
}

export async function setMiniIslandVisible(visible: boolean): Promise<boolean> {
  if (!isTauriRuntime()) return visible;
  return invoke<boolean>("set_mini_island_visible", { visible });
}

export async function focusMainWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("focus_main_window");
}

export async function windowMinimize(): Promise<void> {
  await window.focusApi?.windowMinimize();
}

export async function windowClose(): Promise<void> {
  await window.focusApi?.windowClose();
}

export async function openSaveDialog(
  defaultPath: string,
): Promise<string | null> {
  if (!window.focusApi) return null;
  return window.focusApi.openSaveDialog(defaultPath);
}

export async function openImportDialog(): Promise<string | null> {
  if (!window.focusApi) return null;
  return window.focusApi.openImportDialog();
}

export async function openExternalUrl(url: string): Promise<void> {
  if (window.focusApi) {
    await window.focusApi.openExternal(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export async function onTimerState(
  cb: (snap: TimerSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<TimerSnapshot>("timer-state", cb);
}

export async function onDataChanged(cb: () => void): Promise<UnlistenFn> {
  return listen("data-changed", () => cb());
}

export async function onSessionFinished(
  cb: (payload: {
    title: string;
    message: string;
    durationMins: number;
  }) => void,
): Promise<UnlistenFn> {
  return listen("session-finished", cb);
}

export async function onThemeChanged(
  cb: (isDark: boolean) => void,
): Promise<UnlistenFn> {
  return listen<boolean>("theme-changed", cb);
}

export async function onMiniVisibilityChanged(
  cb: (visible: boolean) => void,
): Promise<UnlistenFn> {
  return listen<boolean>("mini-visibility-changed", cb);
}

export interface WindowMorphPayload {
  phase: "to-mini" | "from-mini" | "idle";
  top: number;
  right: number;
  bottom: number;
  left: number;
}

export async function onWindowMorph(
  cb: (payload: WindowMorphPayload) => void,
): Promise<UnlistenFn> {
  return listen<WindowMorphPayload>("window-morph", cb);
}

export async function onTaskReminder(
  cb: (payload: TaskReminderEvent) => void,
): Promise<UnlistenFn> {
  return listen<TaskReminderEvent>("task-reminder", cb);
}

export async function onNavigateTab(
  cb: (tab: "timer" | "tasks" | "reports" | "settings") => void,
): Promise<UnlistenFn> {
  return listen<"timer" | "tasks" | "reports" | "settings">("navigate-tab", cb);
}
