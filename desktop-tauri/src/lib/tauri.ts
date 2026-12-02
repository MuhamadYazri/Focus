import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type TimerModeKey = "work" | "short_break" | "long_break";

export interface TimerSnapshot {
  mode: TimerModeKey;
  timeLeft: number;
  totalSecs: number;
  isRunning: boolean;
  cycleCount: number;
  activeTaskTitle?: string | null;
}

export interface BootstrapPayload {
  timer: TimerSnapshot;
  settings: {
    work_duration: number;
    short_break_duration: number;
    long_break_duration: number;
    is_dark_theme: boolean;
    daily_goal_minutes: number;
  };
  tasks: unknown[];
  projects: unknown[];
  sessions: unknown[];
  miniVisible: boolean;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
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
        activeTaskTitle: null,
      },
      settings: {
        work_duration: 25,
        short_break_duration: 5,
        long_break_duration: 15,
        is_dark_theme: true,
        daily_goal_minutes: 120,
      },
      tasks: [],
      projects: [],
      sessions: [],
      miniVisible: false,
    };
  }
  return invoke<BootstrapPayload>("get_bootstrap");
}

export async function timerToggle(): Promise<TimerSnapshot> {
  return invoke<TimerSnapshot>("timer_toggle");
}

export async function timerRestart(): Promise<TimerSnapshot> {
  return invoke<TimerSnapshot>("timer_restart");
}

export async function timerSkip(): Promise<TimerSnapshot> {
  return invoke<TimerSnapshot>("timer_skip");
}

export async function timerSetMode(mode: TimerModeKey): Promise<TimerSnapshot> {
  return invoke<TimerSnapshot>("timer_set_mode", { mode });
}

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

export async function onTimerState(
  cb: (snap: TimerSnapshot) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<TimerSnapshot>("timer-state", (e) => cb(e.payload));
}

export async function onThemeChanged(
  cb: (isDark: boolean) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<boolean>("theme-changed", (e) => cb(e.payload));
}

export async function onMiniVisibilityChanged(
  cb: (visible: boolean) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<boolean>("mini-visibility-changed", (e) => cb(e.payload));
}
