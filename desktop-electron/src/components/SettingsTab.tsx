import { memo, useEffect, useState } from "react";
import { AlertDialog } from "@base-ui/react/alert-dialog";
import { Dialog } from "@base-ui/react/dialog";
import { Switch } from "@base-ui/react/switch";
import { AnimatePresence, motion } from "motion/react";
import {
  Cloud,
  Database,
  Download,
  ExternalLink,
  Eye,
  EyeOff,
  QrCode,
  RefreshCw,
  RotateCcw,
  Timer,
  Trash2,
  Upload,
  Wifi,
  X,
} from "lucide-react";
import { appToast as toast } from "./AppToaster";
import {
  checkForUpdates,
  cloudSyncNow,
  exportBackupToPath,
  getCloudQrSvg,
  getLanQrSvg,
  importBackupFromPath,
  openExternalUrl,
  openImportDialog,
  openSaveDialog,
  resetAllData,
  saveCloudConfig,
  testCloudConnection,
} from "../lib/tauri";
import { cn } from "../lib/utils";
import type {
  BootstrapPayload,
  DesktopSettings,
  SyncStateItem,
  UpdateCheckPayload,
} from "../types";

type SettingsSection = "timer" | "sync" | "data";

const SPRING = { type: "spring" as const, stiffness: 460, damping: 34 };
const GOAL_PRESETS = [2, 4, 6, 8];

interface SettingsTabProps {
  settings: DesktopSettings;
  syncState: SyncStateItem;
  cloudStatus: string;
  lanIp: string;
  deviceName: string;
  appVersion: string;
  onUpdateSettings: (next: DesktopSettings) => Promise<void>;
  onApplyBootstrap: (next: BootstrapPayload) => void;
}

function formatRelativeTime(ts?: number | null): string {
  if (!ts) return "Never synced";
  const diffSec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (diffSec < 15) return "Just now";
  if (diffSec < 60) return `${diffSec}s ago`;
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return `${hrs}h ago`;
  return new Date(ts).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  });
}

function ToggleRow({
  label,
  description,
  checked,
  onCheckedChange,
}: {
  label: string;
  description?: string;
  checked: boolean;
  onCheckedChange: (val: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-6 py-2">
      <div className="max-w-[440px]">
        <div className="text-[14px] font-medium text-[var(--fg)]">{label}</div>
        {description && (
          <div className="mt-0.5 text-[13px] leading-relaxed text-[var(--fg-muted)]">
            {description}
          </div>
        )}
      </div>
      <Switch.Root
        checked={checked}
        onCheckedChange={onCheckedChange}
        className="relative inline-flex h-6 w-10 shrink-0 cursor-pointer items-center rounded-full border border-[var(--border)] bg-[var(--surface-elevated)] p-0.5 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/25 data-[checked]:border-[var(--primary)] data-[checked]:bg-[var(--primary)]"
      >
        <Switch.Thumb className="h-4.5 w-4.5 rounded-full bg-[var(--fg-muted)] shadow-xs transition-transform duration-150 data-[checked]:translate-x-4 data-[checked]:bg-[var(--primary-fg)]" />
      </Switch.Root>
    </div>
  );
}

function StepperRow({
  label,
  description,
  value,
  unit,
  min,
  max,
  step = 1,
  onChange,
}: {
  label: string;
  description?: string;
  value: number;
  unit: string;
  min: number;
  max: number;
  step?: number;
  onChange: (next: number) => void;
}) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => {
    setDraft(String(value));
  }, [value]);

  const commit = () => {
    const parsed = parseInt(draft.trim(), 10);
    if (!Number.isFinite(parsed)) {
      setDraft(String(value));
      return;
    }
    const clamped = Math.max(min, Math.min(max, parsed));
    setDraft(String(clamped));
    if (clamped !== value) onChange(clamped);
  };

  const atMin = value <= min;
  const atMax = value >= max;
  return (
    <div className="flex items-center justify-between gap-6 py-2.5">
      <div className="max-w-[440px]">
        <div className="text-[14px] font-medium text-[var(--fg)]">{label}</div>
        {description && (
          <div className="mt-0.5 text-[12.5px] leading-snug text-[var(--fg-muted)]">
            {description}
          </div>
        )}
      </div>
      <div className="flex items-center gap-1 rounded-[10px] border border-[var(--border)] bg-[var(--bg)] p-1">
        <button
          type="button"
          disabled={atMin}
          aria-label={`Decrease ${label}`}
          onClick={() => onChange(Math.max(min, value - step))}
          className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg text-[15px] text-[var(--fg)] transition-colors hover:bg-[var(--surface-elevated)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/25 disabled:cursor-not-allowed disabled:opacity-30"
        >
          −
        </button>
        <label
          title="Click to enter custom value"
          className="flex h-7 min-w-14 cursor-text items-center justify-center gap-0.5 rounded-md px-1.5 transition-colors hover:bg-[var(--surface-elevated)]/60 focus-within:bg-[var(--surface-elevated)]"
        >
          <input
            type="text"
            inputMode="numeric"
            aria-label={`${label} custom value`}
            value={draft}
            style={{ width: `${Math.max(1, draft.length)}ch` }}
            onChange={(e) => setDraft(e.target.value.replace(/[^\d]/g, ""))}
            onFocus={(e) => e.currentTarget.select()}
            onBlur={commit}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                commit();
                e.currentTarget.blur();
              } else if (e.key === "Escape") {
                setDraft(String(value));
                e.currentTarget.blur();
              }
            }}
            className="min-w-[1ch] bg-transparent text-center text-[14px] font-medium tabular-nums text-[var(--fg)] focus:outline-none"
          />
          <span className="text-[13px] font-medium text-[var(--fg-muted)] select-none">
            {unit}
          </span>
        </label>
        <button
          type="button"
          disabled={atMax}
          aria-label={`Increase ${label}`}
          onClick={() => onChange(Math.min(max, value + step))}
          className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg text-[15px] text-[var(--fg)] transition-colors hover:bg-[var(--surface-elevated)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/25 disabled:cursor-not-allowed disabled:opacity-30"
        >
          +
        </button>
      </div>
    </div>
  );
}

export const SettingsTab = memo(function SettingsTab({
  settings,
  syncState,
  cloudStatus,
  lanIp,
  deviceName,
  appVersion,
  onUpdateSettings,
  onApplyBootstrap,
}: SettingsTabProps) {
  const [section, setSection] = useState<SettingsSection>("timer");
  const isCustomGoal = !GOAL_PRESETS.includes(settings.dailyGoalHours);
  const [customGoalDraft, setCustomGoalDraft] = useState(
    isCustomGoal ? String(settings.dailyGoalHours) : "",
  );

  useEffect(() => {
    setCustomGoalDraft(
      !GOAL_PRESETS.includes(settings.dailyGoalHours)
        ? String(settings.dailyGoalHours)
        : "",
    );
  }, [settings.dailyGoalHours]);

  const commitCustomGoal = () => {
    const parsed = parseInt(customGoalDraft.trim(), 10);
    if (!Number.isFinite(parsed)) {
      setCustomGoalDraft(isCustomGoal ? String(settings.dailyGoalHours) : "");
      return;
    }
    const clamped = Math.max(1, Math.min(16, parsed));
    setCustomGoalDraft(!GOAL_PRESETS.includes(clamped) ? String(clamped) : "");
    if (clamped !== settings.dailyGoalHours) {
      void patchSettings({ dailyGoalHours: clamped });
    }
  };

  // Cloud Sync draft state synced with external syncState updates
  const [cloudUrl, setCloudUrl] = useState(syncState.cloudServerUrl ?? "");
  const [cloudToken, setCloudToken] = useState(syncState.cloudApiToken ?? "");
  const [cloudEnabled, setCloudEnabled] = useState(syncState.cloudSyncEnabled);
  const [showToken, setShowToken] = useState(false);
  const [cloudAction, setCloudAction] = useState<
    "save" | "test" | "sync" | null
  >(null);

  // Sync local draft when bootstrap/restore updates syncState
  useEffect(() => {
    setCloudUrl(syncState.cloudServerUrl ?? "");
    setCloudToken(syncState.cloudApiToken ?? "");
    setCloudEnabled(syncState.cloudSyncEnabled);
  }, [
    syncState.cloudServerUrl,
    syncState.cloudApiToken,
    syncState.cloudSyncEnabled,
  ]);

  const hasUnsavedCloudChanges =
    cloudUrl.trim() !== (syncState.cloudServerUrl ?? "").trim() ||
    cloudToken.trim() !== (syncState.cloudApiToken ?? "").trim();

  const [dataBusy, setDataBusy] = useState<
    "export" | "restore" | "reset" | null
  >(null);
  const [pendingRestorePath, setPendingRestorePath] = useState<string | null>(
    null,
  );
  const [confirmResetOpen, setConfirmResetOpen] = useState(false);

  const [qrModal, setQrModal] = useState<{
    title: string;
    subtitle: string;
    svg: string;
  } | null>(null);

  const [updateState, setUpdateState] = useState<{
    checking: boolean;
    result: UpdateCheckPayload | null;
    error: string | null;
  }>({ checking: false, result: null, error: null });

  const patchSettings = (partial: Partial<DesktopSettings>) => {
    onUpdateSettings({ ...settings, ...partial });
  };

  const handleSaveCloud = async (enabledOverride?: boolean) => {
    const nextEnabled = enabledOverride ?? cloudEnabled;
    setCloudAction("save");
    try {
      const next = await saveCloudConfig(cloudUrl, cloudToken, nextEnabled);
      onApplyBootstrap(next);
      toast.success("Cloud Sync settings saved");
    } catch (e) {
      toast.error(String(e));
    } finally {
      setCloudAction(null);
    }
  };

  const handleTestCloud = async () => {
    setCloudAction("test");
    try {
      const rev = await testCloudConnection(cloudUrl, cloudToken);
      toast.success(`Connected to Home Server (rev #${rev})`);
    } catch (e) {
      toast.error(String(e));
    } finally {
      setCloudAction(null);
    }
  };

  const handleSyncNow = async () => {
    setCloudAction("sync");
    try {
      const next = await cloudSyncNow();
      onApplyBootstrap(next);
      toast.success("Synced with Home Server");
    } catch (e) {
      toast.error(String(e));
    } finally {
      setCloudAction(null);
    }
  };

  const handleShowCloudQr = async () => {
    if (!cloudUrl.trim() || !cloudToken.trim()) {
      toast.error("Enter Server URL and API Token first");
      return;
    }
    try {
      const svg = await getCloudQrSvg(cloudUrl, cloudToken);
      setQrModal({
        title: "Cloud Sync QR",
        subtitle: "Scan from Focus Android → Profile → Scan Cloud QR",
        svg,
      });
    } catch (e) {
      toast.error(String(e));
    }
  };

  const handleShowLanQr = async () => {
    try {
      const svg = await getLanQrSvg();
      setQrModal({
        title: "LAN P2P Pairing QR",
        subtitle: `${deviceName} · ${lanIp}:54321`,
        svg,
      });
    } catch (e) {
      toast.error(String(e));
    }
  };

  const handleExport = async () => {
    if (dataBusy) return;
    setDataBusy("export");
    try {
      const today = new Date().toISOString().slice(0, 10);
      const path = await openSaveDialog(`focus-backup-${today}.json`);
      if (!path) return;
      await exportBackupToPath(path);
      toast.success("Backup exported");
    } catch (e) {
      toast.error(String(e));
    } finally {
      setDataBusy(null);
    }
  };

  const handlePickRestoreFile = async () => {
    if (dataBusy) return;
    const selected = await openImportDialog();
    if (!selected || typeof selected !== "string") return;
    setPendingRestorePath(selected);
  };

  const handleConfirmRestore = async () => {
    if (!pendingRestorePath || dataBusy) return;
    setDataBusy("restore");
    try {
      const next = await importBackupFromPath(pendingRestorePath);
      onApplyBootstrap(next);
      setPendingRestorePath(null);
      toast.success(
        `Restored ${next.sessions.length.toLocaleString()} sessions across synced devices`,
      );
    } catch (e) {
      toast.error(String(e));
    } finally {
      setDataBusy(null);
    }
  };

  const handleConfirmReset = async () => {
    if (dataBusy) return;
    setDataBusy("reset");
    try {
      const next = await resetAllData();
      onApplyBootstrap(next);
      setConfirmResetOpen(false);
      toast.success("All data reset");
    } catch (e) {
      toast.error(String(e));
    } finally {
      setDataBusy(null);
    }
  };

  const handleCheckUpdates = async () => {
    setUpdateState({ checking: true, result: null, error: null });
    try {
      const res = await checkForUpdates();
      setUpdateState({ checking: false, result: res, error: null });
    } catch (e) {
      setUpdateState({ checking: false, result: null, error: String(e) });
    }
  };

  const statusMeta: Record<string, { label: string; dot: string }> = {
    synced: { label: "Synced", dot: "bg-[#10b981]" },
    syncing: { label: "Syncing", dot: "bg-[#f97316]" },
    offline_queued: { label: "Offline queued", dot: "bg-[#f97316]" },
    auth_error: { label: "Auth error", dot: "bg-[#ef4444]" },
    disabled: { label: "Disabled", dot: "bg-neutral-500" },
  };
  const statusInfo = statusMeta[cloudStatus] ?? statusMeta.disabled;

  const pendingRestoreFilename = pendingRestorePath
    ? pendingRestorePath.split(/[/\\]/).pop() ?? pendingRestorePath
    : "";

  const NAV_ITEMS: {
    id: SettingsSection;
    label: string;
    icon: typeof Timer;
    dot?: string;
  }[] = [
    { id: "timer", label: "Timer & goal", icon: Timer },
    {
      id: "sync",
      label: "Cloud & LAN sync",
      icon: Cloud,
      dot: cloudEnabled ? statusInfo.dot : undefined,
    },
    { id: "data", label: "Data & updates", icon: Database },
  ];

  return (
    <div className="flex h-full w-full justify-center overflow-hidden">
      <div className="flex h-full w-full max-w-[1040px] items-start gap-6 overflow-hidden">
        {/* Left Sidebar Navigation (240px, elevated card matching TasksTab) */}
        <aside className="isolate flex w-60 shrink-0 flex-col space-y-1 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-3">
          <div className="px-3 pb-1.5 text-[12px] font-medium text-[var(--fg-muted)]">
            Settings
          </div>
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = section === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setSection(item.id)}
                className={cn(
                  "relative z-10 flex h-9 w-full items-center justify-between rounded-[10px] px-3 text-[14px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/20",
                  active
                    ? "text-[var(--primary-fg)]"
                    : "text-[var(--fg-muted)] hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]",
                )}
              >
                {active && (
                  <motion.span
                    layoutId="settings-sidebar-pill"
                    transition={SPRING}
                    className="absolute inset-0 -z-10 rounded-[10px] bg-[var(--primary)] shadow-xs"
                  />
                )}
                <span className="flex items-center gap-2.5">
                  <Icon className="h-4 w-4 stroke-[1.6]" />
                  <span>{item.label}</span>
                </span>
                {item.dot && (
                  <span className={cn("h-2 w-2 rounded-full", item.dot)} />
                )}
              </button>
            );
          })}
        </aside>

        {/* Right Content Area */}
        <section className="h-full min-w-0 flex-1 overflow-y-auto pr-1 [contain:layout_paint]">
          <div className="max-w-[740px]">
          <AnimatePresence mode="wait">
            {section === "timer" && (
              <motion.div
                key="timer"
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -6 }}
                transition={{ duration: 0.14 }}
                className="space-y-4 pb-4"
              >
                <div>
                  <h2 className="text-[18px] font-medium tracking-tight">
                    Timer & goal
                  </h2>
                  <p className="mt-0.5 text-[13px] text-[var(--fg-muted)]">
                    Session lengths, daily focus target, and automation behavior
                  </p>
                </div>

                <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5">
                  <div className="mb-2 text-[15px] font-medium">Intervals</div>
                  <div className="divide-y divide-[var(--border)]">
                    <StepperRow
                      label="Focus duration"
                      description="Default length of each focused work session"
                      value={settings.workDuration}
                      unit="m"
                      min={1}
                      max={180}
                      step={5}
                      onChange={(v) => patchSettings({ workDuration: v })}
                    />
                    <StepperRow
                      label="Short break"
                      description="Quick recovery pause between focus sessions"
                      value={settings.shortBreakDuration}
                      unit="m"
                      min={1}
                      max={60}
                      onChange={(v) => patchSettings({ shortBreakDuration: v })}
                    />
                    <StepperRow
                      label="Long break"
                      description="Extended recharge after completing a full cycle"
                      value={settings.longBreakDuration}
                      unit="m"
                      min={1}
                      max={90}
                      step={5}
                      onChange={(v) => patchSettings({ longBreakDuration: v })}
                    />
                    <StepperRow
                      label="Long break interval"
                      description="Number of focus sessions before a long break"
                      value={settings.longBreakInterval}
                      unit="x"
                      min={1}
                      max={12}
                      onChange={(v) => patchSettings({ longBreakInterval: v })}
                    />
                  </div>
                </div>

                <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5">
                  <div className="mb-3 flex items-center justify-between">
                    <span className="text-[15px] font-medium">
                      Daily focus goal
                    </span>
                    <span className="tabular-nums text-[13px] text-[var(--fg-muted)]">
                      {settings.dailyGoalHours}h per day
                    </span>
                  </div>
                  <div className="grid grid-cols-5 gap-2">
                    {GOAL_PRESETS.map((h) => (
                      <motion.button
                        key={h}
                        whileTap={{ scale: 0.96 }}
                        onClick={() => patchSettings({ dailyGoalHours: h })}
                        className={cn(
                          "h-9 cursor-pointer rounded-[10px] border text-[13px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/20",
                          settings.dailyGoalHours === h
                            ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                            : "border-[var(--border)] bg-[var(--bg)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                        )}
                      >
                        {h}h
                      </motion.button>
                    ))}
                    <label
                      className={cn(
                        "flex h-9 cursor-text items-center justify-center rounded-[10px] border px-2 text-[13px] font-medium transition-colors focus-within:ring-2 focus-within:ring-[var(--fg)]/25",
                        isCustomGoal
                          ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                          : "border-[var(--border)] bg-[var(--bg)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                      )}
                    >
                      <input
                        type="text"
                        inputMode="numeric"
                        aria-label="Custom daily focus goal in hours"
                        placeholder="Custom"
                        value={customGoalDraft}
                        style={
                          customGoalDraft
                            ? { width: `${Math.max(1, customGoalDraft.length)}ch` }
                            : undefined
                        }
                        onChange={(e) =>
                          setCustomGoalDraft(
                            e.target.value.replace(/[^\d]/g, ""),
                          )
                        }
                        onFocus={(e) => e.currentTarget.select()}
                        onBlur={commitCustomGoal}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") {
                            commitCustomGoal();
                            e.currentTarget.blur();
                          } else if (e.key === "Escape") {
                            setCustomGoalDraft(
                              isCustomGoal
                                ? String(settings.dailyGoalHours)
                                : "",
                            );
                            e.currentTarget.blur();
                          }
                        }}
                        className={cn(
                          "bg-transparent text-center text-[13px] font-medium tabular-nums focus:outline-none",
                          customGoalDraft ? "min-w-[1ch]" : "w-full min-w-0",
                          isCustomGoal
                            ? "text-[var(--primary-fg)] placeholder:text-[var(--primary-fg)]/60"
                            : "text-[var(--fg)] placeholder:text-[var(--fg-muted)]",
                        )}
                      />
                      {customGoalDraft && (
                        <span className="text-[13px] font-medium select-none">
                          h
                        </span>
                      )}
                    </label>
                  </div>
                </div>

                <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5">
                  <div className="mb-1 text-[15px] font-medium">Behavior</div>
                  <div className="divide-y divide-[var(--border)]">
                    <ToggleRow
                      label="Auto-start breaks"
                      description="Begin break countdown automatically after finishing a focus session"
                      checked={settings.autoStartBreaks}
                      onCheckedChange={(v) =>
                        patchSettings({ autoStartBreaks: v })
                      }
                    />
                    <ToggleRow
                      label="Auto-start pomodoros"
                      description="Start the next focus session automatically when a break ends"
                      checked={settings.autoStartPomodoros}
                      onCheckedChange={(v) =>
                        patchSettings({ autoStartPomodoros: v })
                      }
                    />
                    <ToggleRow
                      label="Always on top (main window)"
                      description="Keep the full Focus window above other desktop apps"
                      checked={settings.alwaysOnTop}
                      onCheckedChange={(v) => patchSettings({ alwaysOnTop: v })}
                    />
                    <ToggleRow
                      label="Launch at startup"
                      description="Start Focus automatically when you log in to your computer"
                      checked={Boolean(settings.launchAtStartup)}
                      onCheckedChange={(v) =>
                        patchSettings({ launchAtStartup: v })
                      }
                    />
                    <ToggleRow
                      label="Task reminders"
                      description="Show local notifications when scheduled task reminders are due"
                      checked={settings.taskRemindersEnabled !== false}
                      onCheckedChange={(v) =>
                        patchSettings({ taskRemindersEnabled: v })
                      }
                    />
                  </div>
                </div>
              </motion.div>
            )}

            {section === "sync" && (
              <motion.div
                key="sync"
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -6 }}
                transition={{ duration: 0.14 }}
                className="space-y-4 pb-4"
              >
                <div>
                  <h2 className="text-[18px] font-medium tracking-tight">
                    Cloud & LAN sync
                  </h2>
                  <p className="mt-0.5 text-[13px] text-[var(--fg-muted)]">
                    Real-time SSE sync via your Home Server with offline LAN
                    fallback
                  </p>
                </div>

                <div className="space-y-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-6">
                  <div className="flex items-start justify-between gap-4 border-b border-[var(--border)] pb-4">
                    <div>
                      <div className="text-[15px] font-medium">Cloud Sync</div>
                      <div className="mt-0.5 tabular-nums text-[12px] text-[var(--fg-muted)]">
                        Last synced{" "}
                        {formatRelativeTime(syncState.cloudLastSyncTime)} · rev
                        #{syncState.cloudLastServerRev} · epoch #
                        {syncState.cloudDatasetEpoch}
                      </div>
                    </div>
                    <span className="inline-flex shrink-0 items-center gap-1.5 rounded-full border border-[var(--border)] bg-[var(--bg)] px-3 py-1 text-[12px] font-medium">
                      <span
                        className={`h-2 w-2 rounded-full ${statusInfo.dot}`}
                      />
                      {statusInfo.label}
                    </span>
                  </div>

                  <ToggleRow
                    label="Real-time Cloud Sync"
                    description="Push edits immediately and receive SSE updates from Android"
                    checked={cloudEnabled}
                    onCheckedChange={(v) => {
                      setCloudEnabled(v);
                      handleSaveCloud(v);
                    }}
                  />

                  <div className="space-y-3">
                    <div>
                      <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                        Server URL
                      </label>
                      <input
                        value={cloudUrl}
                        onChange={(e) => setCloudUrl(e.target.value)}
                        placeholder="https://focus-sync.yourdomain.com"
                        className="h-10 w-full rounded-[10px] border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[14px] focus:border-[var(--fg)] focus:outline-none"
                      />
                    </div>

                    <div>
                      <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
                        API Token
                      </label>
                      <div className="flex h-10 items-center gap-1.5 rounded-[10px] border border-[var(--border)] bg-[var(--bg)] pr-2.5 focus-within:border-[var(--fg)]">
                        <input
                          type={showToken ? "text" : "password"}
                          value={cloudToken}
                          onChange={(e) => setCloudToken(e.target.value)}
                          placeholder="Bearer token"
                          className="w-full bg-transparent px-3.5 text-[14px] focus:outline-none"
                        />
                        <button
                          type="button"
                          onClick={() => setShowToken((s) => !s)}
                          aria-label={showToken ? "Hide token" : "Show token"}
                          className="text-[var(--fg-muted)] hover:text-[var(--fg)]"
                        >
                          {showToken ? (
                            <EyeOff className="h-4 w-4 stroke-[1.6]" />
                          ) : (
                            <Eye className="h-4 w-4 stroke-[1.6]" />
                          )}
                        </button>
                      </div>
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-2 pt-2">
                      <div className="flex flex-wrap items-center gap-2">
                        <motion.button
                          whileTap={{ scale: 0.96 }}
                          disabled={cloudAction !== null}
                          onClick={() => handleSaveCloud()}
                          className="inline-flex h-9 items-center gap-2 rounded-[10px] bg-[var(--primary)] px-4 text-[13px] font-medium text-[var(--primary-fg)] disabled:opacity-50"
                        >
                          {cloudAction === "save" ? "Saving..." : "Save"}
                          {hasUnsavedCloudChanges && cloudAction !== "save" && (
                            <span className="h-1.5 w-1.5 rounded-full bg-[var(--accent-orange)]" />
                          )}
                        </motion.button>
                        <motion.button
                          whileTap={{ scale: 0.96 }}
                          disabled={cloudAction !== null}
                          onClick={handleTestCloud}
                          className="h-9 rounded-[10px] border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)] disabled:opacity-50"
                        >
                          {cloudAction === "test"
                            ? "Testing..."
                            : "Test connection"}
                        </motion.button>
                        <motion.button
                          whileTap={{ scale: 0.96 }}
                          disabled={cloudAction !== null || !cloudEnabled}
                          onClick={handleSyncNow}
                          className="inline-flex h-9 items-center gap-1.5 rounded-[10px] border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)] disabled:opacity-40"
                        >
                          <RefreshCw
                            className={cn(
                              "h-4 w-4 stroke-[1.6]",
                              cloudAction === "sync" && "animate-spin",
                            )}
                          />
                          Sync now
                        </motion.button>
                      </div>

                      <motion.button
                        whileTap={{ scale: 0.96 }}
                        onClick={handleShowCloudQr}
                        className="inline-flex h-9 items-center gap-1.5 rounded-[10px] border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)]"
                      >
                        <QrCode className="h-4 w-4 stroke-[1.6]" />
                        Cloud QR
                      </motion.button>
                    </div>
                  </div>
                </div>

                {/* LAN P2P Card — Consistent Left Text | Right Action */}
                <div className="flex items-center justify-between gap-6 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-6">
                  <div className="flex min-w-0 max-w-[400px] items-start gap-3">
                    <Wifi className="mt-0.5 h-4 w-4 shrink-0 stroke-[1.6] text-[var(--fg-muted)]" />
                    <div>
                      <div className="text-[15px] font-medium">
                        LAN P2P (Offline fallback)
                      </div>
                      <p className="mt-1 text-[13px] leading-relaxed text-[var(--fg-muted)]">
                        Direct Wi-Fi pairing when away from your Home Server ·{" "}
                        <span className="tabular-nums">
                          {deviceName} ({lanIp}:54321)
                        </span>
                      </p>
                    </div>
                  </div>
                  <motion.button
                    whileTap={{ scale: 0.96 }}
                    onClick={handleShowLanQr}
                    className="inline-flex h-9 shrink-0 items-center gap-1.5 rounded-[10px] border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)]"
                  >
                    <QrCode className="h-4 w-4 stroke-[1.6]" />
                    Show LAN QR
                  </motion.button>
                </div>
              </motion.div>
            )}

            {section === "data" && (
              <motion.div
                key="data"
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -6 }}
                transition={{ duration: 0.14 }}
                className="space-y-4 pb-4"
              >
                <div>
                  <h2 className="text-[18px] font-medium tracking-tight">
                    Data & updates
                  </h2>
                  <p className="mt-0.5 text-[13px] text-[var(--fg-muted)]">
                    Backups, authoritative restore, reset, and desktop releases
                  </p>
                </div>

                {/* Card 1: Backup & Restore — Consistent Left Text | Right Buttons */}
                <div className="flex items-center justify-between gap-6 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-6">
                  <div className="max-w-[360px]">
                    <div className="text-[15px] font-medium">
                      Backup & restore
                    </div>
                    <p className="mt-1 text-[13px] leading-relaxed text-[var(--fg-muted)]">
                      Export JSON anytime. Restoring asks for confirmation
                      before replacing all synced devices.
                    </p>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    <motion.button
                      whileTap={{ scale: 0.96 }}
                      disabled={dataBusy !== null}
                      onClick={handleExport}
                      className="inline-flex h-9 items-center gap-2 rounded-[10px] bg-[var(--primary)] px-3.5 text-[13px] font-medium text-[var(--primary-fg)] disabled:opacity-50"
                    >
                      <Download className="h-4 w-4 stroke-[1.6]" />
                      {dataBusy === "export" ? "Exporting..." : "Export JSON"}
                    </motion.button>
                    <motion.button
                      whileTap={{ scale: 0.96 }}
                      disabled={dataBusy !== null}
                      onClick={handlePickRestoreFile}
                      className="inline-flex h-9 items-center gap-2 rounded-[10px] border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)] disabled:opacity-50"
                    >
                      <Upload className="h-4 w-4 stroke-[1.6]" />
                      Restore JSON
                    </motion.button>
                  </div>
                </div>

                {/* Card 2: App Updates — Consistent Left Text | Right Button */}
                <div className="space-y-3 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-6">
                  <div className="flex items-center justify-between gap-6">
                    <div className="max-w-[380px]">
                      <div className="text-[15px] font-medium">App updates</div>
                      <p className="mt-1 text-[13px] leading-relaxed text-[var(--fg-muted)]">
                        Focus Desktop v{appVersion}
                        {updateState.result && !updateState.result.update
                          ? " · Up to date with latest GitHub release"
                          : ""}
                      </p>
                    </div>
                    <motion.button
                      whileTap={{ scale: 0.96 }}
                      disabled={updateState.checking}
                      onClick={handleCheckUpdates}
                      className="inline-flex h-9 shrink-0 items-center gap-2 rounded-[10px] border border-[var(--border)] bg-[var(--bg)] px-4 text-[13px] font-medium hover:bg-[var(--surface-elevated)] disabled:opacity-50"
                    >
                      <RotateCcw
                        className={cn(
                          "h-4 w-4 stroke-[1.6]",
                          updateState.checking && "animate-spin",
                        )}
                      />
                      {updateState.checking
                        ? "Checking..."
                        : "Check for updates"}
                    </motion.button>
                  </div>

                  {updateState.error && (
                    <p className="text-[13px] text-[#ef4444]">
                      {updateState.error}
                    </p>
                  )}
                  {updateState.result?.update && (
                    <div className="flex items-center justify-between gap-4 rounded-xl border border-[var(--border)] bg-[var(--bg)] p-3.5">
                      <div>
                        <div className="text-[14px] font-medium">
                          {updateState.result.update.releaseName ||
                            updateState.result.update.versionName}
                        </div>
                        <div className="text-[12px] text-[var(--fg-muted)]">
                          New release available on GitHub
                        </div>
                      </div>
                      <button
                        onClick={() =>
                          openExternalUrl(
                            updateState.result!.update!.downloadUrl,
                          )
                        }
                        className="inline-flex h-9 shrink-0 items-center gap-1.5 rounded-[10px] bg-[var(--primary)] px-3.5 text-[13px] font-medium text-[var(--primary-fg)]"
                      >
                        Download
                        <ExternalLink className="h-4 w-4 stroke-[1.6]" />
                      </button>
                    </div>
                  )}
                </div>

                {/* Card 3: Danger Zone — Consistent Left Text | Right Action */}
                <div className="flex items-center justify-between gap-6 rounded-2xl border border-[#ef4444]/25 bg-[var(--surface)] p-6">
                  <div className="max-w-[380px]">
                    <div className="text-[15px] font-medium text-[#ef4444]">
                      Danger zone
                    </div>
                    <p className="mt-1 text-[13px] leading-relaxed text-[var(--fg-muted)]">
                      Permanently clear all tasks, categories, and sessions
                      across this device and Cloud Sync.
                    </p>
                  </div>
                  <motion.button
                    whileTap={{ scale: 0.96 }}
                    disabled={dataBusy !== null}
                    onClick={() => setConfirmResetOpen(true)}
                    className="inline-flex h-9 shrink-0 items-center gap-2 rounded-[10px] border border-[#ef4444]/30 bg-[#ef4444]/10 px-4 text-[13px] font-medium text-[#ef4444] hover:bg-[#ef4444]/15 disabled:opacity-50"
                  >
                    <Trash2 className="h-4 w-4 stroke-[1.6]" />
                    Reset all data
                  </motion.button>
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </div>
      </section>
      </div>

      {/* QR Code Modal */}
      <Dialog.Root
        open={qrModal !== null}
        modal="trap-focus"
        onOpenChange={(open) => {
          if (!open) setQrModal(null);
        }}
      >
        <Dialog.Portal>
          <Dialog.Backdrop className="fixed inset-0 z-40 bg-black/55 transition-opacity duration-100 ease-out will-change-[opacity] data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
          <Dialog.Popup className="fixed top-1/2 left-1/2 z-50 w-full max-w-xs -translate-x-1/2 -translate-y-1/2 transform-gpu rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-6 text-center text-[var(--fg)] shadow-lg outline-none will-change-[transform,opacity] [contain:layout_paint] transition-[opacity,transform] duration-100 ease-out data-[starting-style]:scale-[0.98] data-[starting-style]:opacity-0 data-[ending-style]:scale-[0.98] data-[ending-style]:opacity-0">
            <div className="mb-4 flex items-center justify-between">
              <Dialog.Title className="text-[16px] font-medium">
                {qrModal?.title}
              </Dialog.Title>
              <Dialog.Close className="rounded-lg p-1.5 text-[var(--fg-muted)] hover:bg-[var(--surface)]">
                <X className="h-4 w-4 stroke-[1.6]" />
              </Dialog.Close>
            </div>
            {qrModal && (
              <div
                className="mx-auto inline-block overflow-hidden rounded-xl border border-[var(--border)] bg-white p-3"
                dangerouslySetInnerHTML={{ __html: qrModal.svg }}
              />
            )}
            <p className="mt-3 text-[12px] text-[var(--fg-muted)]">
              {qrModal?.subtitle}
            </p>
          </Dialog.Popup>
        </Dialog.Portal>
      </Dialog.Root>

      {/* Confirm Restore AlertDialog */}
      <AlertDialog.Root
        open={pendingRestorePath !== null}
        onOpenChange={(open) => {
          if (!open && dataBusy !== "restore") setPendingRestorePath(null);
        }}
      >
        <AlertDialog.Portal>
          <AlertDialog.Backdrop className="fixed inset-0 z-40 bg-black/55 transition-opacity duration-100 ease-out will-change-[opacity] data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
          <AlertDialog.Popup className="fixed top-1/2 left-1/2 z-50 w-full max-w-sm -translate-x-1/2 -translate-y-1/2 transform-gpu rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-6 text-[var(--fg)] shadow-lg outline-none will-change-[transform,opacity] [contain:layout_paint] transition-[opacity,transform] duration-100 ease-out data-[starting-style]:scale-[0.98] data-[starting-style]:opacity-0 data-[ending-style]:scale-[0.98] data-[ending-style]:opacity-0">
            <AlertDialog.Title className="text-[16px] font-medium">
              Restore backup?
            </AlertDialog.Title>
            <AlertDialog.Description className="mt-2 text-[13px] leading-relaxed text-[var(--fg-muted)]">
              Restoring{" "}
              <span className="font-medium text-[var(--fg)]">
                {pendingRestoreFilename}
              </span>{" "}
              will replace all tasks, categories, and focus sessions on this
              device, your Home Server, and Android.
            </AlertDialog.Description>
            <div className="mt-6 flex justify-end gap-2">
              <AlertDialog.Close
                disabled={dataBusy === "restore"}
                className="h-9 rounded-[10px] border border-[var(--border)] px-4 text-[13px] font-medium text-[var(--fg-muted)] hover:text-[var(--fg)] disabled:opacity-50"
              >
                Cancel
              </AlertDialog.Close>
              <motion.button
                whileTap={{ scale: 0.97 }}
                disabled={dataBusy === "restore"}
                onClick={handleConfirmRestore}
                className="h-9 rounded-[10px] bg-[var(--primary)] px-4 text-[13px] font-medium text-[var(--primary-fg)] disabled:opacity-50"
              >
                {dataBusy === "restore" ? "Restoring..." : "Restore & replace"}
              </motion.button>
            </div>
          </AlertDialog.Popup>
        </AlertDialog.Portal>
      </AlertDialog.Root>

      {/* Confirm Reset AlertDialog */}
      <AlertDialog.Root
        open={confirmResetOpen}
        onOpenChange={(open) => {
          if (!open && dataBusy !== "reset") setConfirmResetOpen(false);
        }}
      >
        <AlertDialog.Portal>
          <AlertDialog.Backdrop className="fixed inset-0 z-40 bg-black/55 transition-opacity duration-100 ease-out will-change-[opacity] data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
          <AlertDialog.Popup className="fixed top-1/2 left-1/2 z-50 w-full max-w-sm -translate-x-1/2 -translate-y-1/2 transform-gpu rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-6 text-[var(--fg)] shadow-lg outline-none will-change-[transform,opacity] [contain:layout_paint] transition-[opacity,transform] duration-100 ease-out data-[starting-style]:scale-[0.98] data-[starting-style]:opacity-0 data-[ending-style]:scale-[0.98] data-[ending-style]:opacity-0">
            <AlertDialog.Title className="text-[16px] font-medium">
              Reset all data?
            </AlertDialog.Title>
            <AlertDialog.Description className="mt-2 text-[13px] leading-relaxed text-[var(--fg-muted)]">
              This permanently clears all tasks, categories, and focus sessions
              on this device and across your synced Home Server and Android app.
            </AlertDialog.Description>
            <div className="mt-6 flex justify-end gap-2">
              <AlertDialog.Close
                disabled={dataBusy === "reset"}
                className="h-9 rounded-[10px] border border-[var(--border)] px-4 text-[13px] font-medium text-[var(--fg-muted)] hover:text-[var(--fg)] disabled:opacity-50"
              >
                Cancel
              </AlertDialog.Close>
              <motion.button
                whileTap={{ scale: 0.97 }}
                disabled={dataBusy === "reset"}
                onClick={handleConfirmReset}
                className="h-9 rounded-[10px] bg-[#ef4444] px-4 text-[13px] font-medium text-white disabled:opacity-50"
              >
                {dataBusy === "reset" ? "Resetting..." : "Reset everything"}
              </motion.button>
            </div>
          </AlertDialog.Popup>
        </AlertDialog.Portal>
      </AlertDialog.Root>
    </div>
  );
});
