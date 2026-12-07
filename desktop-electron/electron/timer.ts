import crypto from "node:crypto";
import type { SessionItem, TimerModeKey, TimerSnapshot } from "../src/types";
import type { FocusStorage } from "./storage";

export interface SessionFinishedEvent {
  title: string;
  message: string;
  durationMins: number;
}

export class FocusTimerEngine {
  private mode: TimerModeKey = "work";
  private timeLeft: number;
  private totalSecs: number;
  private isRunning = false;
  private cycleCount = 1;
  private activeTaskId: string | null = null;
  private interval: NodeJS.Timeout | null = null;

  constructor(
    private readonly storage: FocusStorage,
    private readonly onState: (snap: TimerSnapshot) => void,
    private readonly onSessionFinished: (evt: SessionFinishedEvent) => void,
    private readonly onDataMutated: () => void,
  ) {
    const initial = this.modeDurationSecs("work");
    this.timeLeft = initial;
    this.totalSecs = initial;
  }

  private modeDurationSecs(mode: TimerModeKey): number {
    const s = this.storage.settings;
    if (mode === "work") {
      const task = this.getActiveTask();
      const mins = task?.durationMinutes ?? s.workDuration;
      return Math.max(1, mins || 25) * 60;
    }
    if (mode === "short_break") {
      return Math.max(1, s.shortBreakDuration || 5) * 60;
    }
    return Math.max(1, s.longBreakDuration || 15) * 60;
  }

  private getActiveTask() {
    if (!this.activeTaskId) return null;
    return (
      this.storage.tasks.find(
        (t) => t.id === this.activeTaskId && !t.isDeleted,
      ) ?? null
    );
  }

  public snapshot(): TimerSnapshot {
    const task = this.getActiveTask();
    return {
      mode: this.mode,
      timeLeft: this.timeLeft,
      totalSecs: this.totalSecs,
      isRunning: this.isRunning,
      cycleCount: this.cycleCount,
      activeTaskId: task ? task.id : null,
      activeTaskTitle: task ? task.title : null,
    };
  }

  private emit(): void {
    this.onState(this.snapshot());
  }

  private startTicker(): void {
    if (this.interval) return;
    this.interval = setInterval(() => {
      if (!this.isRunning) return;
      if (this.timeLeft > 1) {
        this.timeLeft -= 1;
        this.emit();
      } else {
        this.completeCurrentPhase();
      }
    }, 1000);
  }

  private stopTicker(): void {
    if (this.interval) {
      clearInterval(this.interval);
      this.interval = null;
    }
  }

  public togglePlay(): TimerSnapshot {
    this.isRunning = !this.isRunning;
    if (this.isRunning) {
      this.startTicker();
    } else {
      this.stopTicker();
    }
    this.emit();
    return this.snapshot();
  }

  public restart(): TimerSnapshot {
    this.isRunning = false;
    this.stopTicker();
    const secs = this.modeDurationSecs(this.mode);
    this.timeLeft = secs;
    this.totalSecs = secs;
    this.emit();
    return this.snapshot();
  }

  public setMode(mode: TimerModeKey): TimerSnapshot {
    this.isRunning = false;
    this.stopTicker();
    this.mode = mode;
    const secs = this.modeDurationSecs(mode);
    this.timeLeft = secs;
    this.totalSecs = secs;
    this.emit();
    return this.snapshot();
  }

  public skip(): TimerSnapshot {
    this.isRunning = false;
    this.stopTicker();
    const interval = Math.max(1, this.storage.settings.longBreakInterval || 4);
    if (this.mode === "work") {
      if (this.cycleCount >= interval) {
        this.mode = "long_break";
      } else {
        this.mode = "short_break";
      }
    } else {
      if (this.mode === "long_break") {
        this.cycleCount = 1;
      } else {
        this.cycleCount += 1;
      }
      this.mode = "work";
    }
    const secs = this.modeDurationSecs(this.mode);
    this.timeLeft = secs;
    this.totalSecs = secs;
    this.emit();
    return this.snapshot();
  }

  public selectTask(taskId: string | null): TimerSnapshot {
    this.activeTaskId = taskId;
    if (!this.isRunning && this.mode === "work") {
      const secs = this.modeDurationSecs("work");
      this.timeLeft = secs;
      this.totalSecs = secs;
    }
    this.emit();
    return this.snapshot();
  }

  public startTask(taskId: string): TimerSnapshot {
    this.activeTaskId = taskId;
    this.mode = "work";
    const secs = this.modeDurationSecs("work");
    this.timeLeft = secs;
    this.totalSecs = secs;
    this.isRunning = true;
    this.startTicker();
    this.emit();
    return this.snapshot();
  }

  public refreshDurationIfPaused(): void {
    if (!this.isRunning) {
      const secs = this.modeDurationSecs(this.mode);
      this.timeLeft = secs;
      this.totalSecs = secs;
      this.emit();
    }
  }

  private completeCurrentPhase(): void {
    this.isRunning = false;
    this.stopTicker();

    const s = this.storage.settings;
    const interval = Math.max(1, s.longBreakInterval || 4);
    const finishedMode = this.mode;
    const finishedMins = Math.max(1, Math.round(this.totalSecs / 60));

    if (finishedMode === "work") {
      const now = new Date();
      const dateStr = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
      const task = this.getActiveTask();
      const session: SessionItem = {
        id: crypto.randomUUID(),
        taskId: task ? task.id : null,
        projectId: task?.projectId ?? null,
        duration: finishedMins,
        completedAt: Date.now(),
        dateStr,
        updatedAt: Date.now(),
      };
      this.storage.saveSessions([session, ...this.storage.sessions]);

      if (task) {
        const nextTasks = this.storage.tasks.map((t) =>
          t.id === task.id
            ? {
                ...t,
                completedPomos: t.completedPomos + 1,
                updatedAt: Date.now(),
              }
            : t,
        );
        this.storage.saveTasks(nextTasks);
      }
      this.onDataMutated();

      const nextMode: TimerModeKey =
        this.cycleCount >= interval ? "long_break" : "short_break";
      this.mode = nextMode;
      const nextSecs = this.modeDurationSecs(nextMode);
      this.timeLeft = nextSecs;
      this.totalSecs = nextSecs;

      this.onSessionFinished({
        title: "Focus session complete",
        message: task
          ? `${finishedMins}m logged on ${task.title}`
          : `${finishedMins}m focus session logged`,
        durationMins: finishedMins,
      });

      if (s.autoStartBreaks) {
        this.isRunning = true;
        this.startTicker();
      }
    } else {
      if (finishedMode === "long_break") {
        this.cycleCount = 1;
      } else {
        this.cycleCount += 1;
      }
      this.mode = "work";
      const nextSecs = this.modeDurationSecs("work");
      this.timeLeft = nextSecs;
      this.totalSecs = nextSecs;

      this.onSessionFinished({
        title: "Break finished",
        message: "Ready for your next focus session",
        durationMins: finishedMins,
      });

      if (s.autoStartPomodoros) {
        this.isRunning = true;
        this.startTicker();
      }
    }

    this.emit();
  }

  public dispose(): void {
    this.stopTicker();
  }
}
