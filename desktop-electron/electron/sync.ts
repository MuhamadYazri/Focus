import crypto from "node:crypto";
import http from "node:http";
import os from "node:os";
import QRCode from "qrcode";
import type {
  DesktopSettings,
  ProjectItem,
  SessionItem,
  TaskItem,
  UpdateCheckPayload,
} from "../src/types";
import { DEFAULT_SETTINGS, type FocusStorage } from "./storage";

export type CloudStatusKey =
  | "disabled"
  | "synced"
  | "syncing"
  | "offline_queued"
  | "auth_error";

export const APP_VERSION = "1.1.0";
const LAN_PORT = 54321;

function mergeByIdLww<T extends { id: string; updatedAt?: number }>(
  local: T[],
  remote: T[],
): T[] {
  const map = new Map<string, T>();
  for (const item of local) {
    map.set(item.id, item);
  }
  for (const item of remote) {
    const existing = map.get(item.id);
    if (!existing || (item.updatedAt ?? 0) >= (existing.updatedAt ?? 0)) {
      map.set(item.id, item);
    }
  }
  return Array.from(map.values());
}

function mergeSettingsLww(
  local: DesktopSettings,
  remote?: Partial<DesktopSettings> | null,
): DesktopSettings {
  if (!remote || typeof remote !== "object") return local;
  const rUpdated = remote.updatedAt ?? 0;
  const lUpdated = local.updatedAt ?? 0;
  if (rUpdated >= lUpdated) {
    return {
      ...DEFAULT_SETTINGS,
      ...local,
      ...remote,
      dailyGoalHours:
        typeof remote.dailyGoalHours === "number" && remote.dailyGoalHours > 0
          ? remote.dailyGoalHours
          : local.dailyGoalHours,
    };
  }
  return local;
}

export function getLanIp(): string {
  const nets = os.networkInterfaces();
  for (const list of Object.values(nets)) {
    if (!list) continue;
    for (const net of list) {
      if (net.family === "IPv4" && !net.internal) {
        return net.address;
      }
    }
  }
  return "127.0.0.1";
}

export async function renderQrSvg(payload: string): Promise<string> {
  return QRCode.toString(payload, {
    type: "svg",
    margin: 2,
    width: 200,
    color: { dark: "#111111", light: "#ffffff" },
  });
}

export class FocusSyncManager {
  public readonly deviceId: string;
  public readonly deviceName: string;
  public readonly lanToken: string;
  public cloudStatus: CloudStatusKey = "disabled";
  private lanServer: http.Server | null = null;
  private sseAbort: AbortController | null = null;
  private debounceTimer: NodeJS.Timeout | null = null;

  constructor(
    private readonly storage: FocusStorage,
    private readonly onDataChanged: () => void,
  ) {
    this.deviceName = os.hostname() || "Focus Desktop";
    this.deviceId = crypto
      .createHash("sha256")
      .update(this.deviceName)
      .digest("hex")
      .slice(0, 16);
    this.lanToken = crypto.randomBytes(12).toString("hex");
    if (
      this.storage.syncState.cloudSyncEnabled &&
      this.storage.syncState.cloudServerUrl &&
      this.storage.syncState.cloudApiToken
    ) {
      this.cloudStatus = "synced";
    }
  }

  public getLanPairingUri(): string {
    const ip = getLanIp();
    const params = new URLSearchParams({
      host: ip,
      port: String(LAN_PORT),
      token: this.lanToken,
      name: this.deviceName,
      id: this.deviceId,
    });
    return `focus://pair?${params.toString()}`;
  }

  public getCloudQrPayload(url: string, token: string): string {
    const params = new URLSearchParams({
      url: url.trim().replace(/\/+$/, ""),
      token: token.trim(),
    });
    return `focus://cloud?${params.toString()}`;
  }

  public startLanServer(): void {
    if (this.lanServer) return;
    const server = http.createServer((req, res) => {
      res.setHeader("Content-Type", "application/json");
      const url = req.url || "/";
      if (req.method === "GET" && url === "/api/status") {
        res.end(
          JSON.stringify({
            status: "ok",
            deviceId: this.deviceId,
            deviceName: this.deviceName,
            appVersion: APP_VERSION,
          }),
        );
        return;
      }

      if (req.method === "POST" && url === "/api/sync/exchange") {
        const chunks: Buffer[] = [];
        req.on("data", (c) => chunks.push(c));
        req.on("end", () => {
          try {
            const body = JSON.parse(Buffer.concat(chunks).toString("utf8"));
            this.applyRemoteMerge(body);
            res.end(JSON.stringify(this.buildSyncPacket()));
            this.onDataChanged();
          } catch (err) {
            res.statusCode = 400;
            res.end(JSON.stringify({ error: String(err) }));
          }
        });
        return;
      }

      res.statusCode = 404;
      res.end(JSON.stringify({ error: "not_found" }));
    });

    server.on("error", () => {
      // Port already in use by another instance; non-fatal.
    });
    server.listen(LAN_PORT, "0.0.0.0");
    this.lanServer = server;
  }

  private buildSyncPacket() {
    return {
      deviceId: this.deviceId,
      deviceName: this.deviceName,
      sentAt: Date.now(),
      tasks: this.storage.tasks,
      projects: this.storage.projects,
      sessions: this.storage.sessions,
      settings: this.storage.settings,
    };
  }

  private applyRemoteMerge(payload: {
    tasks?: TaskItem[];
    projects?: ProjectItem[];
    sessions?: SessionItem[];
    settings?: Partial<DesktopSettings> | null;
    serverRev?: number;
    datasetEpoch?: number;
    replace?: boolean;
  }): void {
    const remoteTasks = Array.isArray(payload.tasks) ? payload.tasks : [];
    const remoteProjects = Array.isArray(payload.projects)
      ? payload.projects
      : [];
    const remoteSessions = Array.isArray(payload.sessions)
      ? payload.sessions
      : [];

    if (payload.replace) {
      this.storage.saveTasks(remoteTasks);
      this.storage.saveProjects(remoteProjects);
      this.storage.saveSessions(remoteSessions);
      if (payload.settings) {
        this.storage.saveSettings({
          ...DEFAULT_SETTINGS,
          ...this.storage.settings,
          ...payload.settings,
        });
      }
    } else {
      this.storage.saveTasks(mergeByIdLww(this.storage.tasks, remoteTasks));
      this.storage.saveProjects(
        mergeByIdLww(this.storage.projects, remoteProjects),
      );
      this.storage.saveSessions(
        mergeByIdLww(this.storage.sessions, remoteSessions),
      );
      this.storage.saveSettings(
        mergeSettingsLww(this.storage.settings, payload.settings),
      );
    }

    const nextSync = { ...this.storage.syncState };
    if (typeof payload.serverRev === "number") {
      nextSync.cloudLastServerRev = payload.serverRev;
    }
    if (typeof payload.datasetEpoch === "number") {
      nextSync.cloudDatasetEpoch = payload.datasetEpoch;
    }
    nextSync.cloudDirty = false;
    nextSync.cloudPendingReplace = false;
    nextSync.lastSyncedAt = Date.now();
    this.storage.saveSyncState(nextSync);
  }

  public async testCloudConnection(
    url: string,
    token: string,
  ): Promise<number> {
    const base = url.trim().replace(/\/+$/, "");
    const res = await fetch(`${base}/api/sync/status`, {
      headers: { Authorization: `Bearer ${token.trim()}` },
    });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status}`);
    }
    const json = (await res.json()) as { serverRev?: number; rev?: number };
    return json.serverRev ?? json.rev ?? 0;
  }

  public markDirtyAndSchedule(pendingReplace = false): void {
    if (!this.storage.syncState.cloudSyncEnabled) return;
    this.storage.saveSyncState({
      ...this.storage.syncState,
      cloudDirty: true,
      cloudPendingReplace:
        pendingReplace || this.storage.syncState.cloudPendingReplace,
    });
    if (this.debounceTimer) clearTimeout(this.debounceTimer);
    this.debounceTimer = setTimeout(() => {
      this.syncCloudNow().catch(() => {});
    }, 1200);
  }

  public async syncCloudNow(): Promise<void> {
    const st = this.storage.syncState;
    if (!st.cloudSyncEnabled || !st.cloudServerUrl || !st.cloudApiToken) {
      this.cloudStatus = "disabled";
      return;
    }
    const base = st.cloudServerUrl.replace(/\/+$/, "");
    const headers = {
      "Content-Type": "application/json",
      Authorization: `Bearer ${st.cloudApiToken}`,
    };

    this.cloudStatus = "syncing";
    try {
      const endpoint = st.cloudPendingReplace
        ? `${base}/api/sync/replace`
        : `${base}/api/sync/exchange`;
      const res = await fetch(endpoint, {
        method: "POST",
        headers,
        body: JSON.stringify(this.buildSyncPacket()),
      });
      if (res.status === 401 || res.status === 403) {
        this.cloudStatus = "auth_error";
        throw new Error("Authentication failed");
      }
      if (!res.ok) {
        this.cloudStatus = "offline_queued";
        throw new Error(`Sync failed (HTTP ${res.status})`);
      }
      const data = (await res.json()) as Record<string, unknown>;
      this.applyRemoteMerge(data);
      this.cloudStatus = "synced";
      this.onDataChanged();
    } catch (err) {
      if (this.cloudStatus !== "auth_error") {
        this.cloudStatus = "offline_queued";
      }
      throw err;
    }
  }

  public restartSse(): void {
    if (this.sseAbort) {
      this.sseAbort.abort();
      this.sseAbort = null;
    }
    const st = this.storage.syncState;
    if (!st.cloudSyncEnabled || !st.cloudServerUrl || !st.cloudApiToken) {
      this.cloudStatus = "disabled";
      return;
    }
    const controller = new AbortController();
    this.sseAbort = controller;
    const base = st.cloudServerUrl.replace(/\/+$/, "");
    const token = st.cloudApiToken;

    const connect = async () => {
      while (!controller.signal.aborted) {
        try {
          const res = await fetch(`${base}/api/sync/events`, {
            headers: { Authorization: `Bearer ${token}` },
            signal: controller.signal,
          });
          if (!res.ok || !res.body) {
            await new Promise((r) => setTimeout(r, 8000));
            continue;
          }
          const reader = res.body.getReader();
          const decoder = new TextDecoder();
          let buf = "";
          while (!controller.signal.aborted) {
            const { value, done } = await reader.read();
            if (done) break;
            buf += decoder.decode(value, { stream: true });
            if (buf.includes("\n\n")) {
              buf = "";
              await this.syncCloudNow().catch(() => {});
            }
          }
        } catch {
          if (controller.signal.aborted) break;
          await new Promise((r) => setTimeout(r, 8000));
        }
      }
    };
    void connect();
  }

  public async checkForUpdates(): Promise<UpdateCheckPayload> {
    try {
      const res = await fetch(
        "https://api.github.com/repos/MuhamadYazri/Focus/releases/latest",
        { headers: { "User-Agent": "Focus-Desktop" } },
      );
      if (!res.ok) {
        return { currentVersion: APP_VERSION, update: null };
      }
      const rel = (await res.json()) as {
        tag_name?: string;
        name?: string;
        body?: string;
        html_url?: string;
        assets?: { browser_download_url?: string }[];
      };
      const latest = (rel.tag_name || "").replace(/^v/i, "");
      if (!latest || latest === APP_VERSION) {
        return { currentVersion: APP_VERSION, update: null };
      }
      return {
        currentVersion: APP_VERSION,
        update: {
          versionName: latest,
          releaseName: rel.name || `v${latest}`,
          changelog: rel.body || "",
          downloadUrl:
            rel.assets?.[0]?.browser_download_url || rel.html_url || "",
          htmlUrl: rel.html_url || "",
        },
      };
    } catch {
      return { currentVersion: APP_VERSION, update: null };
    }
  }

  public dispose(): void {
    if (this.debounceTimer) clearTimeout(this.debounceTimer);
    if (this.sseAbort) this.sseAbort.abort();
    if (this.lanServer) this.lanServer.close();
  }
}
