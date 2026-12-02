import { useState } from "react";
import { AlertDialog } from "@base-ui/react/alert-dialog";
import { Dialog } from "@base-ui/react/dialog";
import { Switch } from "@base-ui/react/switch";
import {
  open as openFileDialog,
  save as saveFileDialog,
} from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { motion } from "motion/react";
import {
  Cloud,
  Download,
  ExternalLink,
  Eye,
  EyeOff,
  QrCode,
  RefreshCw,
  RotateCcw,
  Trash2,
  Upload,
  Wifi,
  X,
} from "lucide-react";
import { toast } from "sonner";
import {
  checkForUpdates,
  cloudSyncNow,
  exportBackupToPath,
  getCloudQrSvg,
  getLanQrSvg,
  importBackupFromPath,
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

const GOAL_PRESETS = [2, 4, 6, 8];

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
    <div className="flex items-center justify-between gap-4 py-2">
      <div>
        <div className="text-[14px] font-medium text-[var(--fg)]">{label}</div>
        {description && (
          <div className="mt-0.5 text-[13px] text-[var(--fg-muted)]">
            {description}
          </div>
        )}
      </div>
      <Switch.Root
        checked={checked}
        onCheckedChange={onCheckedChange}
        className="relative inline-flex h-6 w-10 shrink-0 cursor-pointer items-center rounded-full border border-[var(--border)] bg-[var(--surface-elevated)] p-0.5 transition-colors data-[checked]:border-[var(--primary)] data-[checked]:bg-[var(--primary)]"
      >
        <Switch.Thumb className="h-4.5 w-4.5 rounded-full bg-[var(--fg-muted)] shadow-xs transition-transform duration-150 data-[checked]:translate-x-4 data-[checked]:bg-[var(--primary-fg)]" />
      </Switch.Root>
    </div>
  );
}

function StepperRow({
  label,
  value,
  unit,
  min,
  max,
  step = 1,
  onChange,
}: {
  label: string;
  value: number;
  unit: string;
  min: number;
  max: number;
  step?: number;
  onChange: (next: number) => void;
}) {
  return (
    <div className="flex items-center justify-between py-1.5">
      <span className="text-[14px] font-medium text-[var(--fg)]">{label}</span>
      <div className="flex items-center gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--bg)] p-1">
        <button
          onClick={() => onChange(Math.max(min, value - step))}
          className="flex h-7 w-7 items-center justify-center rounded-lg text-[15px] hover:bg-[var(--surface-elevated)]"
        >
          −
        </button>
        <span className="min-w-14 text-center text-[14px] font-medium tabular-nums">
          {value}
          {unit}
        </span>
        <button
          onClick={() => onChange(Math.min(max, value + step))}
          className="flex h-7 w-7 items-center justify-center rounded-lg text-[15px] hover:bg-[var(--surface-elevated)]"
        >
          +
        </button>
      </div>
    </div>
  );
}

export function SettingsTab({
  settings,
  syncState,
  cloudStatus,
  lanIp,
  deviceName,
  appVersion,
  onUpdateSettings,
  onApplyBootstrap,
}: SettingsTabProps) {
  const [cloudUrl, setCloudUrl] = useState(syncState.cloudServerUrl ?? "");
  const [cloudToken, setCloudToken] = useState(syncState.cloudApiToken ?? "");
  const [cloudEnabled, setCloudEnabled] = useState(syncState.cloudSyncEnabled);
  const [showToken, setShowToken] = useState(false);
  const [busyCloud, setBusyCloud] = useState(false);

  const [qrModal, setQrModal] = useState<{
    title: string;
    subtitle: string;
    svg: string;
  } | null>(null);

  const [confirmResetOpen, setConfirmResetOpen] = useState(false);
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
    setBusyCloud(true);
    try {
      const next = await saveCloudConfig(cloudUrl, cloudToken, nextEnabled);
      onApplyBootstrap(next);
      toast.success("Cloud Sync settings saved");
    } catch (e) {
      toast.error(String(e));
    } finally {
      setBusyCloud(false);
    }
  };

  const handleTestCloud = async () => {
    setBusyCloud(true);
    try {
      const rev = await testCloudConnection(cloudUrl, cloudToken);
      toast.success(`Connected to Home Server (rev #${rev})`);
    } catch (e) {
      toast.error(String(e));
    } finally {
      setBusyCloud(false);
    }
  };

  const handleSyncNow = async () => {
    setBusyCloud(true);
    try {
      const next = await cloudSyncNow();
      onApplyBootstrap(next);
      toast.success("Synced with Home Server");
    } catch (e) {
      toast.error(String(e));
    } finally {
      setBusyCloud(false);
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
    const today = new Date().toISOString().slice(0, 10);
    const path = await saveFileDialog({
      defaultPath: `focus-backup-${today}.json`,
      filters: [{ name: "JSON Backup", extensions: ["json"] }],
    });
    if (!path) return;
    try {
      await exportBackupToPath(path);
      toast.success("Backup exported");
    } catch (e) {
      toast.error(String(e));
    }
  };

  const handleImport = async () => {
    const selected = await openFileDialog({
      multiple: false,
      filters: [{ name: "JSON Backup", extensions: ["json"] }],
    });
    if (!selected || typeof selected !== "string") return;
    try {
      const next = await importBackupFromPath(selected);
      onApplyBootstrap(next);
      toast.success(
        `Restored ${next.sessions.length.toLocaleString()} sessions and synced across devices`,
      );
    } catch (e) {
      toast.error(String(e));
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

  return (
    <div className="grid h-full w-full grid-cols-1 gap-5 overflow-y-auto pr-1 lg:grid-cols-2">
      {/* Card 1: Timer & Behavior */}
      <div className="space-y-5 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-6">
        <div className="text-[15px] font-medium">Timer and behavior</div>

        <div className="space-y-1.5">
          <StepperRow
            label="Focus duration"
            value={settings.workDuration}
            unit="m"
            min={5}
            max={120}
            step={5}
            onChange={(v) => patchSettings({ workDuration: v })}
          />
          <StepperRow
            label="Short break"
            value={settings.shortBreakDuration}
            unit="m"
            min={1}
            max={30}
            onChange={(v) => patchSettings({ shortBreakDuration: v })}
          />
          <StepperRow
            label="Long break"
            value={settings.longBreakDuration}
            unit="m"
            min={5}
            max={60}
            step={5}
            onChange={(v) => patchSettings({ longBreakDuration: v })}
          />
          <StepperRow
            label="Long break interval"
            value={settings.longBreakInterval}
            unit="x"
            min={2}
            max={8}
            onChange={(v) => patchSettings({ longBreakInterval: v })}
          />
        </div>

        <div className="border-t border-[var(--border)] pt-4">
          <div className="mb-2.5 flex items-center justify-between text-[14px]">
            <span className="font-medium">Daily goal</span>
            <span className="tabular-nums text-[13px] text-[var(--fg-muted)]">
              {settings.dailyGoalHours}h per day
            </span>
          </div>
          <div className="grid grid-cols-4 gap-2">
            {GOAL_PRESETS.map((h) => (
              <motion.button
                key={h}
                whileTap={{ scale: 0.96 }}
                onClick={() => patchSettings({ dailyGoalHours: h })}
                className={cn(
                  "h-9 rounded-xl border text-[13px] font-medium transition-colors",
                  settings.dailyGoalHours === h
                    ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                    : "border-[var(--border)] bg-[var(--bg)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                )}
              >
                {h}h
              </motion.button>
            ))}
          </div>
        </div>

        <div className="space-y-1 border-t border-[var(--border)] pt-4">
          <ToggleRow
            label="Auto-start breaks"
            checked={settings.autoStartBreaks}
            onCheckedChange={(v) => patchSettings({ autoStartBreaks: v })}
          />
          <ToggleRow
            label="Auto-start pomodoros"
            checked={settings.autoStartPomodoros}
            onCheckedChange={(v) => patchSettings({ autoStartPomodoros: v })}
          />
          <ToggleRow
            label="Always on top (main window)"
            checked={settings.alwaysOnTop}
            onCheckedChange={(v) => patchSettings({ alwaysOnTop: v })}
          />
          <ToggleRow
            label="Dark mode"
            checked={settings.isDarkTheme}
            onCheckedChange={(v) => patchSettings({ isDarkTheme: v })}
          />
        </div>
      </div>

      {/* Card 2: Cloud Sync + LAN P2P */}
      <div className="space-y-5 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-6">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-[15px] font-medium">
            <Cloud className="h-4 w-4 stroke-[1.6] text-[var(--fg-muted)]" />
            <span>Cloud Sync</span>
          </div>
          <span className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border)] bg-[var(--bg)] px-3 py-1 text-[12px] font-medium">
            <span className={`h-2 w-2 rounded-full ${statusInfo.dot}`} />
            {statusInfo.label}
          </span>
        </div>

        <ToggleRow
          label="Real-time Cloud Sync"
          description="Instant SSE sync across Desktop and Android"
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
              className="h-10 w-full rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[14px] focus:border-[var(--fg)] focus:outline-none"
            />
          </div>

          <div>
            <label className="mb-1.5 block text-[12px] font-medium text-[var(--fg-muted)]">
              API Token
            </label>
            <div className="flex h-10 items-center gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--bg)] pr-2.5">
              <input
                type={showToken ? "text" : "password"}
                value={cloudToken}
                onChange={(e) => setCloudToken(e.target.value)}
                placeholder="Bearer token"
                className="w-full bg-transparent px-3.5 text-[14px] focus:outline-none"
              />
              <button
                onClick={() => setShowToken((s) => !s)}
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

          <div className="flex flex-wrap gap-2 pt-1">
            <motion.button
              whileTap={{ scale: 0.96 }}
              disabled={busyCloud}
              onClick={() => handleSaveCloud()}
              className="h-9 rounded-xl bg-[var(--primary)] px-4 text-[13px] font-medium text-[var(--primary-fg)] disabled:opacity-50"
            >
              Save
            </motion.button>
            <motion.button
              whileTap={{ scale: 0.96 }}
              disabled={busyCloud}
              onClick={handleTestCloud}
              className="h-9 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)] disabled:opacity-50"
            >
              Test
            </motion.button>
            <motion.button
              whileTap={{ scale: 0.96 }}
              disabled={busyCloud || !cloudEnabled}
              onClick={handleSyncNow}
              className="inline-flex h-9 items-center gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)] disabled:opacity-40"
            >
              <RefreshCw
                className={cn(
                  "h-3.5 w-3.5 stroke-[1.6]",
                  busyCloud && "animate-spin",
                )}
              />
              Sync now
            </motion.button>
            <motion.button
              whileTap={{ scale: 0.96 }}
              onClick={handleShowCloudQr}
              className="inline-flex h-9 items-center gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)]"
            >
              <QrCode className="h-3.5 w-3.5 stroke-[1.6]" />
              Cloud QR
            </motion.button>
          </div>
        </div>

        {/* LAN P2P Fallback */}
        <div className="flex items-center justify-between border-t border-[var(--border)] pt-4">
          <div className="flex items-center gap-2.5">
            <Wifi className="h-4 w-4 stroke-[1.6] text-[var(--fg-muted)]" />
            <div>
              <div className="text-[14px] font-medium">
                LAN P2P (Offline fallback)
              </div>
              <div className="text-[12px] text-[var(--fg-muted)]">
                {deviceName} · {lanIp}:54321
              </div>
            </div>
          </div>
          <motion.button
            whileTap={{ scale: 0.96 }}
            onClick={handleShowLanQr}
            className="inline-flex h-9 items-center gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3.5 text-[13px] font-medium hover:bg-[var(--surface-elevated)]"
          >
            <QrCode className="h-3.5 w-3.5 stroke-[1.6]" />
            LAN QR
          </motion.button>
        </div>
      </div>

      {/* Card 3: Data Management */}
      <div className="space-y-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-6">
        <div>
          <div className="text-[15px] font-medium">Data management</div>
          <p className="mt-1 text-[13px] leading-relaxed text-[var(--fg-muted)]">
            Export tasks, categories, and sessions as JSON, or restore a backup
            to replace data across all synced devices.
          </p>
        </div>

        <div className="flex flex-wrap gap-2.5">
          <motion.button
            whileTap={{ scale: 0.96 }}
            onClick={handleExport}
            className="inline-flex h-9 items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-4 text-[13px] font-medium hover:bg-[var(--surface-elevated)]"
          >
            <Download className="h-4 w-4 stroke-[1.6]" />
            Export JSON
          </motion.button>
          <motion.button
            whileTap={{ scale: 0.96 }}
            onClick={handleImport}
            className="inline-flex h-9 items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-4 text-[13px] font-medium hover:bg-[var(--surface-elevated)]"
          >
            <Upload className="h-4 w-4 stroke-[1.6]" />
            Restore JSON
          </motion.button>
          <motion.button
            whileTap={{ scale: 0.96 }}
            onClick={() => setConfirmResetOpen(true)}
            className="inline-flex h-9 items-center gap-2 rounded-xl border border-[#ef4444]/30 bg-[#ef4444]/10 px-4 text-[13px] font-medium text-[#ef4444] hover:bg-[#ef4444]/15"
          >
            <Trash2 className="h-4 w-4 stroke-[1.6]" />
            Reset all data
          </motion.button>
        </div>
      </div>

      {/* Card 4: App Updates */}
      <div className="space-y-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-6">
        <div className="flex items-center justify-between gap-3">
          <div>
            <div className="text-[15px] font-medium">App updates</div>
            <div className="mt-0.5 text-[13px] text-[var(--fg-muted)]">
              Current version v{appVersion}
            </div>
          </div>
          <motion.button
            whileTap={{ scale: 0.96 }}
            disabled={updateState.checking}
            onClick={handleCheckUpdates}
            className="inline-flex h-9 items-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-4 text-[13px] font-medium hover:bg-[var(--surface-elevated)] disabled:opacity-50"
          >
            <RotateCcw
              className={cn(
                "h-4 w-4 stroke-[1.6]",
                updateState.checking && "animate-spin",
              )}
            />
            {updateState.checking ? "Checking" : "Check for updates"}
          </motion.button>
        </div>

        {updateState.error && (
          <p className="text-[13px] text-[#ef4444]">{updateState.error}</p>
        )}
        {updateState.result && !updateState.result.update && (
          <p className="text-[13px] text-[#10b981]">
            Up to date (v{updateState.result.currentVersion})
          </p>
        )}
        {updateState.result?.update && (
          <div className="flex items-center justify-between rounded-xl border border-[var(--border)] bg-[var(--bg)] p-3.5">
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
              onClick={() => openUrl(updateState.result!.update!.downloadUrl)}
              className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-[var(--primary)] px-3.5 text-[13px] font-medium text-[var(--primary-fg)]"
            >
              Download
              <ExternalLink className="h-3.5 w-3.5" />
            </button>
          </div>
        )}
      </div>

      {/* QR Code Modal */}
      <Dialog.Root
        open={qrModal !== null}
        onOpenChange={(open) => {
          if (!open) setQrModal(null);
        }}
      >
        <Dialog.Portal>
          <Dialog.Backdrop className="fixed inset-0 z-40 bg-black/50 backdrop-blur-xs transition-opacity duration-150 data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
          <Dialog.Popup className="fixed top-1/2 left-1/2 z-50 w-full max-w-xs -translate-x-1/2 -translate-y-1/2 rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-6 text-center text-[var(--fg)] shadow-2xl outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
            <div className="mb-4 flex items-center justify-between">
              <Dialog.Title className="text-[16px] font-medium">
                {qrModal?.title}
              </Dialog.Title>
              <Dialog.Close className="rounded-lg p-1.5 text-[var(--fg-muted)] hover:bg-[var(--surface)]">
                <X className="h-4 w-4" />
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

      {/* Confirm Reset AlertDialog */}
      <AlertDialog.Root
        open={confirmResetOpen}
        onOpenChange={setConfirmResetOpen}
      >
        <AlertDialog.Portal>
          <AlertDialog.Backdrop className="fixed inset-0 z-40 bg-black/50 backdrop-blur-xs transition-opacity duration-150 data-[starting-style]:opacity-0 data-[ending-style]:opacity-0" />
          <AlertDialog.Popup className="fixed top-1/2 left-1/2 z-50 w-full max-w-sm -translate-x-1/2 -translate-y-1/2 rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-6 text-[var(--fg)] shadow-2xl outline-none transition-[opacity,transform] duration-150 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
            <AlertDialog.Title className="text-[16px] font-medium">
              Reset all data?
            </AlertDialog.Title>
            <AlertDialog.Description className="mt-2 text-[13px] leading-relaxed text-[var(--fg-muted)]">
              This permanently clears all tasks, categories, and focus sessions
              on this device and across your synced Home Server and Android app.
            </AlertDialog.Description>
            <div className="mt-6 flex justify-end gap-2">
              <AlertDialog.Close className="h-9 rounded-xl border border-[var(--border)] px-4 text-[13px] font-medium text-[var(--fg-muted)] hover:text-[var(--fg)]">
                Cancel
              </AlertDialog.Close>
              <motion.button
                whileTap={{ scale: 0.97 }}
                onClick={async () => {
                  const next = await resetAllData();
                  onApplyBootstrap(next);
                  setConfirmResetOpen(false);
                  toast.success("All data reset");
                }}
                className="h-9 rounded-xl bg-[#ef4444] px-4 text-[13px] font-medium text-white"
              >
                Reset everything
              </motion.button>
            </div>
          </AlertDialog.Popup>
        </AlertDialog.Portal>
      </AlertDialog.Root>
    </div>
  );
}
