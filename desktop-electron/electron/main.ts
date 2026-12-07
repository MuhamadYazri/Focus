import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  app,
  BrowserWindow,
  dialog,
  globalShortcut,
  ipcMain,
  Menu,
  nativeImage,
  Notification,
  screen,
  shell,
  Tray,
  type Rectangle,
} from "electron";
import type {
  BootstrapPayload,
  DesktopSettings,
  ProjectItem,
  TaskInput,
  TaskItem,
  TaskReminderEvent,
  TimerModeKey,
} from "../src/types";
import { FocusStorage } from "./storage";
import {
  APP_VERSION,
  FocusSyncManager,
  getLanIp,
  renderQrSvg,
} from "./sync";
import { FocusTimerEngine } from "./timer";

// Enable transparent window compositing + hardware GPU rasterization on Linux
app.commandLine.appendSwitch("enable-transparent-visuals");
app.commandLine.appendSwitch("ignore-gpu-blocklist");
app.commandLine.appendSwitch("enable-gpu-rasterization");
app.commandLine.appendSwitch("enable-zero-copy");

const gotSingleInstanceLock = app.requestSingleInstanceLock();
if (!gotSingleInstanceLock) {
  app.quit();
}

const MINI_WIN_W = 296;
const MINI_WIN_H = 80;
const REMINDER_WIN_W = 368;
const REMINDER_WIN_H = 144;

let mainWin: BrowserWindow | null = null;
let miniWin: BrowserWindow | null = null;
let reminderWin: BrowserWindow | null = null;
let tray: Tray | null = null;
let lastMiniPos: { x: number; y: number } | null = null;
let lastTrayRunning: boolean | null = null;
let lastTrayMode: TimerModeKey | null = null;

function resolveIconPath(): string {
  return path.join(__dirname, "../assets/icon.png");
}

function applyAutoStart(enabled: boolean): void {
  try {
    if (process.platform === "linux") {
      const configHome =
        process.env.XDG_CONFIG_HOME || path.join(os.homedir(), ".config");
      const autostartDir = path.join(configHome, "autostart");
      const desktopFile = path.join(autostartDir, "focus.desktop");
      if (enabled) {
        fs.mkdirSync(autostartDir, { recursive: true });
        const execPath = process.env.APPIMAGE || process.execPath;
        const iconPath = resolveIconPath();
        const entry = [
          "[Desktop Entry]",
          "Type=Application",
          "Version=1.0",
          "Name=Focus",
          "Comment=Minimalist Pomodoro & Task Studio",
          `Exec="${execPath}"`,
          `Icon=${fs.existsSync(iconPath) ? iconPath : "focus"}`,
          "Terminal=false",
          "Categories=Utility;Office;",
          "X-GNOME-Autostart-enabled=true",
          "",
        ].join("\n");
        fs.writeFileSync(desktopFile, entry, "utf8");
      } else if (fs.existsSync(desktopFile)) {
        fs.unlinkSync(desktopFile);
      }
      return;
    }
    app.setLoginItemSettings({ openAtLogin: enabled });
  } catch {
    // Ignore OS permission/packaging edge cases
  }
}

const storage = new FocusStorage();
const syncManager = new FocusSyncManager(storage, () => {
  broadcast("data-changed", undefined);
});
const timerEngine = new FocusTimerEngine(
  storage,
  (snap) => {
    broadcast("timer-state", snap);
    if (snap.isRunning !== lastTrayRunning || snap.mode !== lastTrayMode) {
      lastTrayRunning = snap.isRunning;
      lastTrayMode = snap.mode;
      updateTrayMenu();
    }
  },
  (evt) => {
    broadcast("session-finished", evt);
    broadcast("data-changed", undefined);
    if (
      Notification.isSupported() &&
      (!mainWin || mainWin.isDestroyed() || !mainWin.isVisible() || !mainWin.isFocused())
    ) {
      const iconPath = resolveIconPath();
      new Notification({
        title: evt.title,
        body: evt.message,
        icon: fs.existsSync(iconPath) ? iconPath : undefined,
      }).show();
    }
  },
  () => {
    syncManager.markDirtyAndSchedule(false);
    broadcast("data-changed", undefined);
  },
);

function broadcast(channel: string, payload: unknown): void {
  const skipHidden = channel === "timer-state";
  const targets =
    channel === "theme-changed"
      ? [mainWin, miniWin, reminderWin]
      : [mainWin, miniWin];
  for (const win of targets) {
    if (win && !win.isDestroyed()) {
      if (skipHidden && !win.isVisible()) continue;
      win.webContents.send(channel, payload);
    }
  }
}

function pointInRect(r: Rectangle, x: number, y: number): boolean {
  return x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
}

function buildBootstrap(): BootstrapPayload {
  return {
    timer: timerEngine.snapshot(),
    settings: storage.settings,
    tasks: storage.tasks,
    projects: storage.projects,
    sessions: storage.sessions,
    syncState: storage.syncState,
    cloudStatus: syncManager.cloudStatus,
    lanPairingUri: syncManager.getLanPairingUri(),
    lanIp: getLanIp(),
    deviceName: syncManager.deviceName,
    appVersion: APP_VERSION,
    miniVisible: Boolean(miniWin && !miniWin.isDestroyed() && miniWin.isVisible()),
  };
}

function loadWindowUrl(win: BrowserWindow, query = ""): void {
  const devUrl = process.env.VITE_DEV_SERVER_URL;
  if (devUrl) {
    void win.loadURL(`${devUrl}${query}`);
  } else {
    const indexPath = path.join(__dirname, "../dist/index.html");
    void win.loadFile(indexPath, query ? { search: query.replace(/^\?/, "") } : undefined);
  }
}

function createWindows(): void {
  const preload = path.join(__dirname, "preload.cjs");
  const cursor = screen.getCursorScreenPoint();
  const display = screen.getDisplayNearestPoint(cursor);
  const wa = display.workArea;

  const bgHex = storage.settings.isDarkTheme ? "#0c0c0c" : "#f5f5f7";
  const iconPath = path.join(__dirname, "../assets/icon.png");

  mainWin = new BrowserWindow({
    x: wa.x,
    y: wa.y,
    width: wa.width,
    height: wa.height,
    minWidth: 820,
    minHeight: 600,
    frame: false,
    transparent: false,
    backgroundColor: bgHex,
    icon: fs.existsSync(iconPath) ? iconPath : undefined,
    show: false,
    title: "Focus",
    webPreferences: {
      preload,
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  miniWin = new BrowserWindow({
    width: MINI_WIN_W,
    height: MINI_WIN_H,
    frame: false,
    transparent: true,
    backgroundColor: "#00000000",
    hasShadow: false,
    alwaysOnTop: true,
    skipTaskbar: true,
    resizable: false,
    show: false,
    title: "Focus Mini",
    webPreferences: {
      preload,
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  loadWindowUrl(mainWin);
  loadWindowUrl(miniWin, "?window=mini");

  mainWin.once("ready-to-show", () => {
    if (!mainWin || mainWin.isDestroyed()) return;
    mainWin.setBounds(wa);
    mainWin.show();
    mainWin.focus();
  });

  mainWin.on("closed", () => {
    mainWin = null;
    if (miniWin && !miniWin.isDestroyed()) {
      miniWin.close();
    }
    if (reminderWin && !reminderWin.isDestroyed()) {
      reminderWin.close();
    }
  });
}

function registerIpc(): void {
  ipcMain.handle("get_bootstrap", () => buildBootstrap());

  // Timer controls
  ipcMain.handle("timer_toggle", () => timerEngine.togglePlay());
  ipcMain.handle("timer_restart", () => timerEngine.restart());
  ipcMain.handle("timer_skip", () => timerEngine.skip());
  ipcMain.handle("timer_set_mode", (_e, args: { mode: TimerModeKey }) =>
    timerEngine.setMode(args.mode),
  );
  ipcMain.handle("timer_select_task", (_e, args: { taskId: string | null }) =>
    timerEngine.selectTask(args.taskId),
  );
  ipcMain.handle("timer_start_task", (_e, args: { taskId: string }) =>
    timerEngine.startTask(args.taskId),
  );

  // Sound & Settings
  ipcMain.handle("set_soundscape", (_e, args: { soundscape: string }) => {
    const next: DesktopSettings = {
      ...storage.settings,
      soundscape: args.soundscape,
      updatedAt: Date.now(),
    };
    storage.saveSettings(next);
    syncManager.markDirtyAndSchedule(false);
    broadcast("data-changed", undefined);
    return next;
  });

  ipcMain.handle("set_sound_volume", (_e, args: { volume: number }) => {
    const next: DesktopSettings = {
      ...storage.settings,
      soundVolume: Math.max(0, Math.min(1, args.volume)),
      updatedAt: Date.now(),
    };
    storage.saveSettings(next);
    syncManager.markDirtyAndSchedule(false);
    return next;
  });

  ipcMain.handle("update_settings", (_e, args: { settings: DesktopSettings }) => {
    const prevLaunchAtStartup = Boolean(storage.settings.launchAtStartup);
    const next: DesktopSettings = {
      ...args.settings,
      updatedAt: Date.now(),
    };
    storage.saveSettings(next);
    if (Boolean(next.launchAtStartup) !== prevLaunchAtStartup) {
      applyAutoStart(Boolean(next.launchAtStartup));
    }
    timerEngine.refreshDurationIfPaused();
    syncManager.markDirtyAndSchedule(false);
    if (mainWin && !mainWin.isDestroyed()) {
      mainWin.setBackgroundColor(next.isDarkTheme ? "#0c0c0c" : "#f5f5f7");
    }
    broadcast("theme-changed", next.isDarkTheme);
    broadcast("data-changed", undefined);
    return buildBootstrap();
  });

  ipcMain.handle("set_dark_theme", (_e, args: { isDark: boolean }) => {
    const next: DesktopSettings = {
      ...storage.settings,
      isDarkTheme: args.isDark,
      updatedAt: Date.now(),
    };
    storage.saveSettings(next);
    syncManager.markDirtyAndSchedule(false);
    if (mainWin && !mainWin.isDestroyed()) {
      mainWin.setBackgroundColor(args.isDark ? "#0c0c0c" : "#f5f5f7");
    }
    broadcast("theme-changed", args.isDark);
  });

  // Tasks CRUD
  ipcMain.handle("create_task", (_e, args: { input: TaskInput }) => {
    const now = Date.now();
    const task: TaskItem = {
      id: crypto.randomUUID(),
      title: args.input.title.trim(),
      projectId: args.input.projectId,
      estimatedPomos: Math.max(0, args.input.estimatedPomos ?? 0),
      completedPomos: 0,
      completed: false,
      priority: args.input.priority || "NORMAL",
      scheduleType: args.input.scheduleType || "TODAY",
      scheduledDate: args.input.scheduledDate,
      weeklyDaysCsv: args.input.weeklyDaysCsv,
      subtasksJson: args.input.subtasksJson || "[]",
      durationMinutes: args.input.durationMinutes,
      reminderTime: args.input.reminderTime?.trim() || null,
      createdAt: now,
      updatedAt: now,
      isDeleted: false,
    };
    storage.saveTasks([task, ...storage.tasks]);
    syncManager.markDirtyAndSchedule(false);
    broadcast("data-changed", undefined);
    return buildBootstrap();
  });

  ipcMain.handle("update_task", (_e, args: { id: string; input: TaskInput }) => {
    const now = Date.now();
    snoozedReminders.delete(args.id);
    const next = storage.tasks.map((t) =>
      t.id === args.id
        ? {
            ...t,
            title: args.input.title.trim(),
            projectId: args.input.projectId,
            estimatedPomos: Math.max(0, args.input.estimatedPomos ?? 0),
            priority: args.input.priority || "NORMAL",
            scheduleType: args.input.scheduleType || "TODAY",
            scheduledDate: args.input.scheduledDate,
            weeklyDaysCsv: args.input.weeklyDaysCsv,
            subtasksJson: args.input.subtasksJson || "[]",
            durationMinutes: args.input.durationMinutes,
            reminderTime: args.input.reminderTime?.trim() || null,
            updatedAt: now,
          }
        : t,
    );
    storage.saveTasks(next);
    timerEngine.refreshDurationIfPaused();
    syncManager.markDirtyAndSchedule(false);
    broadcast("data-changed", undefined);
    return buildBootstrap();
  });

  ipcMain.handle("toggle_task_completed", (_e, args: { id: string }) => {
    const now = Date.now();
    snoozedReminders.delete(args.id);
    const next = storage.tasks.map((t) =>
      t.id === args.id ? { ...t, completed: !t.completed, updatedAt: now } : t,
    );
    storage.saveTasks(next);
    syncManager.markDirtyAndSchedule(false);
    broadcast("data-changed", undefined);
    return buildBootstrap();
  });

  ipcMain.handle(
    "toggle_subtask",
    (_e, args: { taskId: string; subtaskId: string }) => {
      const now = Date.now();
      const next = storage.tasks.map((t) => {
        if (t.id !== args.taskId) return t;
        try {
          const subs = JSON.parse(t.subtasksJson || "[]") as {
            id: string;
            title: string;
            completed: boolean;
          }[];
          const updated = subs.map((s) =>
            s.id === args.subtaskId ? { ...s, completed: !s.completed } : s,
          );
          return { ...t, subtasksJson: JSON.stringify(updated), updatedAt: now };
        } catch {
          return t;
        }
      });
      storage.saveTasks(next);
      syncManager.markDirtyAndSchedule(false);
      broadcast("data-changed", undefined);
      return buildBootstrap();
    },
  );

  ipcMain.handle("delete_task", (_e, args: { id: string }) => {
    const now = Date.now();
    snoozedReminders.delete(args.id);
    const next = storage.tasks.map((t) =>
      t.id === args.id ? { ...t, isDeleted: true, updatedAt: now } : t,
    );
    storage.saveTasks(next);
    if (timerEngine.snapshot().activeTaskId === args.id) {
      timerEngine.selectTask(null);
    }
    syncManager.markDirtyAndSchedule(false);
    broadcast("data-changed", undefined);
    return buildBootstrap();
  });

  ipcMain.handle(
    "snooze_task_reminder",
    (_e, args: { taskId: string; minutes?: number }) => {
      const mins = Math.max(1, args.minutes || 10);
      snoozedReminders.set(args.taskId, Date.now() + mins * 60_000);
    },
  );

  ipcMain.handle(
    "complete_task_from_reminder",
    (_e, args: { taskId: string }) => {
      const now = Date.now();
      snoozedReminders.delete(args.taskId);
      const next = storage.tasks.map((t) => {
        if (t.id !== args.taskId) return t;
        const sched = (t.scheduleType || "").toLowerCase();
        const clearReminder = sched === "today" || sched === "date";
        return {
          ...t,
          completed: true,
          reminderTime: clearReminder ? null : t.reminderTime,
          updatedAt: now,
        };
      });
      storage.saveTasks(next);
      syncManager.markDirtyAndSchedule(false);
      broadcast("data-changed", undefined);
      return buildBootstrap();
    },
  );

  ipcMain.handle("reminder_run_task", (_e, args: { taskId: string }) => {
    snoozedReminders.delete(args.taskId);
    timerEngine.selectTask(args.taskId);
    if (miniWin && !miniWin.isDestroyed() && miniWin.isVisible()) {
      toggleMiniFromSystem();
    } else if (mainWin && !mainWin.isDestroyed()) {
      if (mainWin.isMinimized()) mainWin.restore();
      mainWin.show();
      mainWin.focus();
    }
    if (mainWin && !mainWin.isDestroyed()) {
      mainWin.webContents.send("navigate-tab", "timer");
    }
  });

  ipcMain.handle("hide_reminder_window", () => {
    if (reminderWin && !reminderWin.isDestroyed()) {
      reminderWin.destroy();
    }
    reminderWin = null;
    reminderWinReady = false;
  });

  ipcMain.handle("get_pending_reminders", () => {
    reminderWinReady = true;
    const items = pendingReminderPayloads.splice(0, pendingReminderPayloads.length);
    if (items.length > 0 && reminderWin && !reminderWin.isDestroyed()) {
      reminderWin.showInactive();
    }
    return items;
  });

  ipcMain.handle(
    "resize_reminder_window",
    (_e, args: { height: number }) => {
      if (!reminderWin || reminderWin.isDestroyed()) return;
      const clampedH = Math.max(120, Math.min(440, Math.round(args.height)));
      const b = reminderWin.getBounds();
      reminderWin.setBounds({
        x: b.x,
        y: b.y,
        width: REMINDER_WIN_W,
        height: clampedH,
      });
    },
  );

  // Projects / Categories CRUD
  ipcMain.handle(
    "create_project",
    (_e, args: { name: string; color: string }) => {
      const now = Date.now();
      const project: ProjectItem = {
        id: crypto.randomUUID(),
        name: args.name.trim(),
        color: args.color || "#6E6A63",
        updatedAt: now,
        isDeleted: false,
      };
      storage.saveProjects([...storage.projects, project]);
      syncManager.markDirtyAndSchedule(false);
      broadcast("data-changed", undefined);
      return buildBootstrap();
    },
  );

  ipcMain.handle("delete_project", (_e, args: { id: string }) => {
    const now = Date.now();
    storage.saveProjects(
      storage.projects.map((p) =>
        p.id === args.id ? { ...p, isDeleted: true, updatedAt: now } : p,
      ),
    );
    storage.saveTasks(
      storage.tasks.map((t) =>
        t.projectId === args.id ? { ...t, projectId: null, updatedAt: now } : t,
      ),
    );
    syncManager.markDirtyAndSchedule(false);
    broadcast("data-changed", undefined);
    return buildBootstrap();
  });

  // Cloud Sync, LAN QR, Backup, Updates
  ipcMain.handle(
    "save_cloud_config",
    (_e, args: { url: string; token: string; enabled: boolean }) => {
      const trimmedUrl = args.url.trim().replace(/\/+$/, "");
      const trimmedToken = args.token.trim();
      storage.saveSyncState({
        ...storage.syncState,
        cloudServerUrl: trimmedUrl || null,
        cloudApiToken: trimmedToken || null,
        cloudSyncEnabled: args.enabled,
      });
      syncManager.restartSse();
      broadcast("data-changed", undefined);
      return buildBootstrap();
    },
  );

  ipcMain.handle(
    "test_cloud_connection",
    (_e, args: { url: string; token: string }) =>
      syncManager.testCloudConnection(args.url, args.token),
  );

  ipcMain.handle("cloud_sync_now", async () => {
    await syncManager.syncCloudNow();
    return buildBootstrap();
  });

  ipcMain.handle("get_cloud_qr_svg", (_e, args: { url: string; token: string }) =>
    renderQrSvg(syncManager.getCloudQrPayload(args.url, args.token)),
  );

  ipcMain.handle("get_lan_qr_svg", () =>
    renderQrSvg(syncManager.getLanPairingUri()),
  );

  ipcMain.handle("export_backup_to_path", (_e, args: { path: string }) => {
    fs.writeFileSync(args.path, storage.exportBackupJson(), "utf8");
  });

  ipcMain.handle("import_backup_from_path", (_e, args: { path: string }) => {
    const raw = fs.readFileSync(args.path, "utf8");
    storage.importBackupJson(raw);
    timerEngine.selectTask(null);
    timerEngine.refreshDurationIfPaused();
    syncManager.markDirtyAndSchedule(true);
    broadcast("data-changed", undefined);
    return buildBootstrap();
  });

  ipcMain.handle("reset_all_data", () => {
    storage.saveTasks([]);
    storage.saveProjects([]);
    storage.saveSessions([]);
    timerEngine.selectTask(null);
    timerEngine.restart();
    syncManager.markDirtyAndSchedule(true);
    broadcast("data-changed", undefined);
    return buildBootstrap();
  });

  ipcMain.handle("check_for_updates", () => syncManager.checkForUpdates());

  // Window actions & Dialogs
  ipcMain.handle("window_minimize", () => {
    mainWin?.minimize();
  });

  ipcMain.handle("window_close", () => {
    mainWin?.close();
  });

  ipcMain.handle("focus_main_window", () => {
    if (!mainWin || mainWin.isDestroyed()) return;
    if (mainWin.isMinimized()) mainWin.restore();
    mainWin.show();
    mainWin.focus();
  });

  ipcMain.handle(
    "dialog_save_backup",
    async (_e, args: { defaultPath: string }) => {
      if (!mainWin) return null;
      const res = await dialog.showSaveDialog(mainWin, {
        defaultPath: args.defaultPath,
        filters: [{ name: "JSON Backup", extensions: ["json"] }],
      });
      return res.canceled ? null : res.filePath ?? null;
    },
  );

  ipcMain.handle("dialog_open_backup", async () => {
    if (!mainWin) return null;
    const res = await dialog.showOpenDialog(mainWin, {
      properties: ["openFile"],
      filters: [{ name: "JSON Backup", extensions: ["json"] }],
    });
    return res.canceled ? null : res.filePaths[0] ?? null;
  });

  ipcMain.handle("open_external", (_e, args: { url: string }) =>
    shell.openExternal(args.url),
  );

  // Multi-monitor 60fps Dynamic Island GPU clip-path morphing
  ipcMain.handle(
    "set_mini_island_visible",
    async (_e, args: { visible: boolean }) => {
      if (!mainWin || !miniWin || mainWin.isDestroyed() || miniWin.isDestroyed()) {
        return false;
      }

      if (args.visible) {
        const mainBounds = mainWin.getBounds();
        const display = screen.getDisplayMatching(mainBounds);
        const wa = display.workArea;

        let targetMini: { x: number; y: number };
        if (
          lastMiniPos &&
          pointInRect(
            display.bounds,
            lastMiniPos.x + MINI_WIN_W / 2,
            lastMiniPos.y + MINI_WIN_H / 2,
          )
        ) {
          targetMini = lastMiniPos;
        } else {
          targetMini = {
            x: Math.round(wa.x + (wa.width - MINI_WIN_W) / 2),
            y: Math.round(wa.y + 16),
          };
        }

        miniWin.webContents.send("timer-state", timerEngine.snapshot());
        miniWin.setAlwaysOnTop(true, "floating");
        miniWin.setBounds({
          x: targetMini.x,
          y: targetMini.y,
          width: MINI_WIN_W,
          height: MINI_WIN_H,
        });
        miniWin.showInactive();
        mainWin.hide();
      } else {
        const miniBounds = miniWin.getBounds();
        lastMiniPos = { x: miniBounds.x, y: miniBounds.y };

        // Expand onto whichever monitor the user dragged Mini Island to
        const targetDisplay = screen.getDisplayNearestPoint({
          x: Math.round(miniBounds.x + MINI_WIN_W / 2),
          y: Math.round(miniBounds.y + MINI_WIN_H / 2),
        });
        const wa = targetDisplay.workArea;

        mainWin.webContents.send("timer-state", timerEngine.snapshot());
        broadcast("mini-visibility-changed", args.visible);
        if (mainWin.isMinimized()) mainWin.restore();
        mainWin.setBounds(wa);
        mainWin.show();
        mainWin.focus();
        miniWin.hide();
        updateTrayMenu();
        return args.visible;
      }

      broadcast("mini-visibility-changed", args.visible);
      updateTrayMenu();
      return args.visible;
    },
  );
}

function toggleMiniFromSystem(): void {
  if (!mainWin || mainWin.isDestroyed() || !miniWin || miniWin.isDestroyed()) {
    return;
  }
  const currentlyMini = miniWin.isVisible();
  if (!currentlyMini) {
    const mainBounds = mainWin.getBounds();
    const display = screen.getDisplayMatching(mainBounds);
    const wa = display.workArea;
    const targetMini =
      lastMiniPos &&
      pointInRect(
        display.bounds,
        lastMiniPos.x + MINI_WIN_W / 2,
        lastMiniPos.y + MINI_WIN_H / 2,
      )
        ? lastMiniPos
        : {
            x: Math.round(wa.x + (wa.width - MINI_WIN_W) / 2),
            y: Math.round(wa.y + 16),
          };
    miniWin.webContents.send("timer-state", timerEngine.snapshot());
    miniWin.setAlwaysOnTop(true, "floating");
    miniWin.setBounds({
      x: targetMini.x,
      y: targetMini.y,
      width: MINI_WIN_W,
      height: MINI_WIN_H,
    });
    miniWin.showInactive();
    mainWin.hide();
    broadcast("mini-visibility-changed", true);
  } else {
    const miniBounds = miniWin.getBounds();
    lastMiniPos = { x: miniBounds.x, y: miniBounds.y };
    const targetDisplay = screen.getDisplayNearestPoint({
      x: Math.round(miniBounds.x + MINI_WIN_W / 2),
      y: Math.round(miniBounds.y + MINI_WIN_H / 2),
    });
    const wa = targetDisplay.workArea;
    mainWin.webContents.send("timer-state", timerEngine.snapshot());
    broadcast("mini-visibility-changed", false);
    if (mainWin.isMinimized()) mainWin.restore();
    mainWin.setBounds(wa);
    mainWin.show();
    mainWin.focus();
    miniWin.hide();
  }
  updateTrayMenu();
}

function updateTrayMenu(): void {
  if (!tray || tray.isDestroyed()) return;
  const snap = timerEngine.snapshot();
  const modeLabel =
    snap.mode === "short_break"
      ? "Short Break"
      : snap.mode === "long_break"
        ? "Long Break"
        : "Focus";
  const isMini = Boolean(miniWin && !miniWin.isDestroyed() && miniWin.isVisible());

  const menu = Menu.buildFromTemplate([
    {
      label: `${modeLabel} · ${snap.isRunning ? "Running" : "Paused"}`,
      enabled: false,
    },
    { type: "separator" },
    {
      label: snap.isRunning ? "Pause" : "Start Focus",
      click: () => {
        timerEngine.togglePlay();
      },
    },
    {
      label: isMini ? "Expand to Full Window" : "Mini Island (Ctrl+Shift+M)",
      click: () => toggleMiniFromSystem(),
    },
    {
      label: "Show Focus",
      click: () => {
        if (isMini) {
          toggleMiniFromSystem();
        } else if (mainWin && !mainWin.isDestroyed()) {
          if (mainWin.isMinimized()) mainWin.restore();
          mainWin.show();
          mainWin.focus();
        }
      },
    },
    { type: "separator" },
    {
      label: "Quit Focus",
      click: () => app.quit(),
    },
  ]);

  tray.setToolTip(`Focus · ${modeLabel} (${snap.isRunning ? "Running" : "Paused"})`);
  tray.setContextMenu(menu);
}

function createTray(): void {
  const iconPath = resolveIconPath();
  if (!fs.existsSync(iconPath)) return;
  const img = nativeImage
    .createFromPath(iconPath)
    .resize({ width: 22, height: 22 });
  tray = new Tray(img);
  tray.on("click", () => {
    if (mainWin && !mainWin.isDestroyed()) {
      if (miniWin && !miniWin.isDestroyed() && miniWin.isVisible()) {
        toggleMiniFromSystem();
      } else if (mainWin.isVisible() && mainWin.isFocused()) {
        mainWin.minimize();
      } else {
        if (mainWin.isMinimized()) mainWin.restore();
        mainWin.show();
        mainWin.focus();
      }
    }
  });
  updateTrayMenu();
}

let rolloverTimer: NodeJS.Timeout | null = null;
let reminderTimer: NodeJS.Timeout | null = null;
const snoozedReminders = new Map<string, number>();
const firedReminders = new Set<string>();
let firedRemindersDate = "";

function localTodayStr(d = new Date()): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function isTaskDueToday(task: TaskItem, todayStr: string, todayDow: number): boolean {
  const sched = (task.scheduleType || "").toLowerCase();
  if (sched === "today" || sched === "daily") return true;
  if (sched === "date") return task.scheduledDate === todayStr;
  if (sched === "weekly") {
    const days = (task.weeklyDaysCsv || "")
      .split(",")
      .map((s) => parseInt(s.trim(), 10))
      .filter((n) => !Number.isNaN(n));
    return todayDow === 0
      ? days.includes(0) || days.includes(7)
      : days.includes(todayDow);
  }
  return false;
}

let reminderWinReady = false;
const pendingReminderPayloads: TaskReminderEvent[] = [];

function ensureReminderWindow(): BrowserWindow {
  if (reminderWin && !reminderWin.isDestroyed()) {
    return reminderWin;
  }
  const preload = path.join(__dirname, "preload.cjs");
  const cursor = screen.getCursorScreenPoint();
  const display = screen.getDisplayNearestPoint(cursor);
  const wa = display.workArea;
  const x = Math.round(wa.x + wa.width - REMINDER_WIN_W - 14);
  const y = Math.round(wa.y + 14);

  reminderWinReady = false;
  reminderWin = new BrowserWindow({
    x,
    y,
    width: REMINDER_WIN_W,
    height: REMINDER_WIN_H,
    frame: false,
    transparent: true,
    backgroundColor: "#00000000",
    hasShadow: false,
    alwaysOnTop: true,
    skipTaskbar: true,
    resizable: false,
    show: false,
    title: "Focus Reminder",
    webPreferences: {
      preload,
      contextIsolation: true,
      nodeIntegration: false,
    },
  });
  reminderWin.setAlwaysOnTop(true, "floating");
  reminderWin.on("closed", () => {
    reminderWin = null;
    reminderWinReady = false;
  });
  loadWindowUrl(reminderWin, "?window=reminder");
  return reminderWin;
}

function fireTaskReminder(task: TaskItem, isSnoozed: boolean): void {
  const project = task.projectId
    ? storage.projects.find((p) => p.id === task.projectId && !p.isDeleted)
    : undefined;
  const isFocusTask = (task.estimatedPomos || 0) > 0;
  const payload: TaskReminderEvent = {
    taskId: task.id,
    title: task.title,
    categoryName: project?.name ?? null,
    isFocusTask,
    reminderTime: task.reminderTime || "",
    isSnoozed,
  };

  if (reminderWin && !reminderWin.isDestroyed() && reminderWinReady) {
    const cursor = screen.getCursorScreenPoint();
    const display = screen.getDisplayNearestPoint(cursor);
    const wa = display.workArea;
    const x = Math.round(wa.x + wa.width - REMINDER_WIN_W - 14);
    const y = Math.round(wa.y + 14);
    const curBounds = reminderWin.getBounds();
    reminderWin.setAlwaysOnTop(true, "floating");
    reminderWin.setBounds({
      x,
      y,
      width: REMINDER_WIN_W,
      height: Math.max(REMINDER_WIN_H, curBounds.height),
    });
    reminderWin.webContents.send("task-reminder", payload);
    reminderWin.showInactive();
  } else {
    const idx = pendingReminderPayloads.findIndex(
      (p) => p.taskId === payload.taskId,
    );
    if (idx >= 0) pendingReminderPayloads.splice(idx, 1);
    pendingReminderPayloads.unshift(payload);
    ensureReminderWindow();
  }
}

function checkTaskReminders(): void {
  if (storage.settings.taskRemindersEnabled === false) return;

  const nowDate = new Date();
  const nowMs = nowDate.getTime();
  const todayStr = localTodayStr(nowDate);
  const todayDow = nowDate.getDay();

  if (firedRemindersDate !== todayStr) {
    firedReminders.clear();
    firedRemindersDate = todayStr;
  }

  // 1. Check snoozed reminders
  for (const [taskId, dueMs] of snoozedReminders.entries()) {
    if (nowMs >= dueMs) {
      snoozedReminders.delete(taskId);
      const task = storage.tasks.find((t) => t.id === taskId);
      if (task && !task.isDeleted && !task.completed) {
        fireTaskReminder(task, true);
      }
    }
  }

  // 2. Check scheduled task reminders (15-min grace window)
  for (const task of storage.tasks) {
    if (task.isDeleted || task.completed || !task.reminderTime) continue;
    if (!isTaskDueToday(task, todayStr, todayDow)) continue;

    const match = /^(\d{1,2}):(\d{2})$/.exec(task.reminderTime.trim());
    if (!match) continue;
    const hh = Number(match[1]);
    const mm = Number(match[2]);
    if (hh < 0 || hh > 23 || mm < 0 || mm > 59) continue;

    const due = new Date(
      nowDate.getFullYear(),
      nowDate.getMonth(),
      nowDate.getDate(),
      hh,
      mm,
      0,
      0,
    ).getTime();
    const diff = nowMs - due;
    if (diff >= 0 && diff <= 15 * 60_000) {
      const key = `${task.id}:${todayStr}:${task.reminderTime.trim()}`;
      if (!firedReminders.has(key)) {
        firedReminders.add(key);
        fireTaskReminder(task, false);
      }
    }
  }
}

function runDailyRollover(): void {
  const { changed, deletedIds } = storage.performDailyRolloverIfNeeded();
  if (!changed) return;
  const activeId = timerEngine.snapshot().activeTaskId;
  if (activeId && deletedIds.includes(activeId)) {
    timerEngine.selectTask(null);
  }
  syncManager.markDirtyAndSchedule(false);
  broadcast("data-changed", undefined);
}

if (gotSingleInstanceLock) {
  app.on("second-instance", () => {
    if (miniWin && !miniWin.isDestroyed() && miniWin.isVisible()) {
      toggleMiniFromSystem();
      return;
    }
    if (mainWin && !mainWin.isDestroyed()) {
      if (mainWin.isMinimized()) mainWin.restore();
      mainWin.show();
      mainWin.focus();
    }
  });

  app.whenReady().then(() => {
    runDailyRollover();
    rolloverTimer = setInterval(runDailyRollover, 60_000);
    reminderTimer = setInterval(checkTaskReminders, 15_000);
    registerIpc();
    syncManager.startLanServer();
    syncManager.restartSse();
    createWindows();
    createTray();
    if (storage.settings.launchAtStartup) {
      applyAutoStart(true);
    }
    setTimeout(checkTaskReminders, 3_000);

    try {
      globalShortcut.register("CommandOrControl+Shift+M", () => {
        toggleMiniFromSystem();
      });
    } catch {
      // Ignore if desktop environment already bound Ctrl+Shift+M
    }
  });
}

app.on("will-quit", () => {
  globalShortcut.unregisterAll();
  if (tray && !tray.isDestroyed()) {
    tray.destroy();
    tray = null;
  }
});

app.on("before-quit", () => {
  if (rolloverTimer) {
    clearInterval(rolloverTimer);
    rolloverTimer = null;
  }
  if (reminderTimer) {
    clearInterval(reminderTimer);
    reminderTimer = null;
  }
  timerEngine.dispose();
  syncManager.dispose();
});

app.on("window-all-closed", () => {
  app.quit();
});
