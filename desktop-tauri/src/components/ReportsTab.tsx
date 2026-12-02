import { useMemo, useState } from "react";
import { Tooltip } from "@base-ui/react/tooltip";
import { AnimatePresence, motion } from "motion/react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import {
  Bar,
  BarChart,
  ResponsiveContainer,
  Tooltip as RechartsTooltip,
  XAxis,
  YAxis,
} from "recharts";
import { cn } from "../lib/utils";
import type { DesktopSettings, ProjectItem, SessionItem } from "../types";

type ReportPeriod = "daily" | "weekly" | "monthly" | "all";

const PERIODS: { id: ReportPeriod; label: string }[] = [
  { id: "daily", label: "Daily" },
  { id: "weekly", label: "Weekly" },
  { id: "monthly", label: "Monthly" },
  { id: "all", label: "All" },
];

const SPRING = { type: "spring" as const, stiffness: 460, damping: 34 };
const UNCAT_KEY = "__uncategorized__";

interface ReportsTabProps {
  sessions: SessionItem[];
  projects: ProjectItem[];
  settings: DesktopSettings;
}

function toIsoDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function addDays(d: Date, delta: number): Date {
  const next = new Date(d);
  next.setDate(next.getDate() + delta);
  return next;
}

function startOfIsoWeek(d: Date): Date {
  const copy = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const day = copy.getDay(); // 0=Sun..6=Sat
  const diff = day === 0 ? -6 : 1 - day;
  copy.setDate(copy.getDate() + diff);
  return copy;
}

/** Always formats in hours & minutes (never days), even for All-time totals. */
function formatHoursMinutes(totalMins: number): string {
  const mins = Math.max(0, Math.round(totalMins));
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  if (h === 0) return `${m}m`;
  if (m === 0) return `${h.toLocaleString()}h`;
  return `${h.toLocaleString()}h ${m}m`;
}

function formatShortDate(iso: string): string {
  const [y, m, d] = iso.split("-").map(Number);
  if (!y || !m || !d) return iso;
  return new Date(y, m - 1, d).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  });
}

function formatMonthLabel(year: number, monthIdx: number): string {
  return new Date(year, monthIdx, 1).toLocaleDateString(undefined, {
    month: "short",
    year: "numeric",
  });
}

export function ReportsTab({ sessions, projects, settings }: ReportsTabProps) {
  const [period, setPeriod] = useState<ReportPeriod>("weekly");
  const [offset, setOffset] = useState(0);

  const projectMap = useMemo(() => {
    const map = new Map<string, ProjectItem>();
    for (const p of projects) {
      map.set(p.id, p);
    }
    return map;
  }, [projects]);

  const today = useMemo(() => {
    const now = new Date();
    return new Date(now.getFullYear(), now.getMonth(), now.getDate());
  }, []);
  const todayIso = useMemo(() => toIsoDate(today), [today]);

  // Compute date range, filtered sessions, and stacked bar chart data
  const report = useMemo(() => {
    let rangeLabel = "All time";
    let filtered: SessionItem[] = [];
    const buckets: {
      label: string;
      key: string;
      values: Record<string, number>;
    }[] = [];

    if (period === "daily") {
      const target = addDays(today, offset);
      const iso = toIsoDate(target);
      rangeLabel =
        offset === 0
          ? `Today · ${formatShortDate(iso)}`
          : target.toLocaleDateString(undefined, {
              weekday: "short",
              month: "short",
              day: "numeric",
              year: "numeric",
            });
      filtered = sessions.filter((s) => s.dateStr === iso);
      for (let h = 0; h < 24; h += 2) {
        buckets.push({
          key: String(h),
          label: `${String(h).padStart(2, "0")}`,
          values: {},
        });
      }
      for (const s of filtered) {
        const dt = new Date(s.completedAt);
        const idx = Math.floor(dt.getHours() / 2);
        const cat = s.projectId || UNCAT_KEY;
        if (buckets[idx]) {
          buckets[idx].values[cat] =
            (buckets[idx].values[cat] ?? 0) + s.duration;
        }
      }
    } else if (period === "weekly") {
      const monday = addDays(startOfIsoWeek(today), offset * 7);
      const sunday = addDays(monday, 6);
      const startIso = toIsoDate(monday);
      const endIso = toIsoDate(sunday);
      rangeLabel = `${formatShortDate(startIso)} – ${formatShortDate(endIso)}`;
      filtered = sessions.filter(
        (s) => s.dateStr >= startIso && s.dateStr <= endIso,
      );
      const dayNames = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
      for (let i = 0; i < 7; i++) {
        const iso = toIsoDate(addDays(monday, i));
        buckets.push({ key: iso, label: dayNames[i], values: {} });
      }
      const bMap = new Map(buckets.map((b) => [b.key, b]));
      for (const s of filtered) {
        const b = bMap.get(s.dateStr);
        if (b) {
          const cat = s.projectId || UNCAT_KEY;
          b.values[cat] = (b.values[cat] ?? 0) + s.duration;
        }
      }
    } else if (period === "monthly") {
      const ref = new Date(today.getFullYear(), today.getMonth() + offset, 1);
      const year = ref.getFullYear();
      const month = ref.getMonth();
      const daysInMonth = new Date(year, month + 1, 0).getDate();
      const prefix = `${year}-${String(month + 1).padStart(2, "0")}`;
      rangeLabel = formatMonthLabel(year, month);
      filtered = sessions.filter((s) => s.dateStr.startsWith(prefix));
      for (let d = 1; d <= daysInMonth; d++) {
        const iso = `${prefix}-${String(d).padStart(2, "0")}`;
        buckets.push({
          key: iso,
          label: d % 5 === 1 || d === daysInMonth ? String(d) : "",
          values: {},
        });
      }
      const bMap = new Map(buckets.map((b) => [b.key, b]));
      for (const s of filtered) {
        const b = bMap.get(s.dateStr);
        if (b) {
          const cat = s.projectId || UNCAT_KEY;
          b.values[cat] = (b.values[cat] ?? 0) + s.duration;
        }
      }
    } else {
      filtered = sessions;
      // Last 12 months
      for (let i = 11; i >= 0; i--) {
        const d = new Date(today.getFullYear(), today.getMonth() - i, 1);
        const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
        const label = d.toLocaleDateString(undefined, { month: "short" });
        buckets.push({ key, label, values: {} });
      }
      const bMap = new Map(buckets.map((b) => [b.key, b]));
      for (const s of filtered) {
        const key = s.dateStr.slice(0, 7);
        const b = bMap.get(key);
        if (b) {
          const cat = s.projectId || UNCAT_KEY;
          b.values[cat] = (b.values[cat] ?? 0) + s.duration;
        }
      }
    }

    const totalMins = filtered.reduce((acc, s) => acc + s.duration, 0);
    const catTotals = new Map<string, number>();
    for (const s of filtered) {
      const cat = s.projectId || UNCAT_KEY;
      catTotals.set(cat, (catTotals.get(cat) ?? 0) + s.duration);
    }

    const activeCatKeys = [...catTotals.entries()]
      .sort((a, b) => b[1] - a[1])
      .map(([k]) => k);

    const chartData = buckets.map((b) => {
      const row: Record<string, string | number> = {
        label: b.label,
        key: b.key,
      };
      for (const k of activeCatKeys) {
        row[k] = b.values[k] ?? 0;
      }
      return row;
    });

    const categories = activeCatKeys.map((k) => {
      const mins = catTotals.get(k) ?? 0;
      const proj = k === UNCAT_KEY ? undefined : projectMap.get(k);
      return {
        key: k,
        name: proj?.name ?? "Uncategorized",
        color: proj?.color ?? "#737373",
        mins,
        pct: totalMins > 0 ? Math.round((mins / totalMins) * 100) : 0,
      };
    });

    return {
      rangeLabel,
      totalMins,
      sessionCount: filtered.length,
      avgMins:
        filtered.length > 0 ? Math.round(totalMins / filtered.length) : 0,
      chartData,
      categories,
    };
  }, [period, offset, sessions, today, projectMap]);

  // Today's daily goal KPI
  const todayMins = useMemo(
    () =>
      sessions
        .filter((s) => s.dateStr === todayIso)
        .reduce((acc, s) => acc + s.duration, 0),
    [sessions, todayIso],
  );
  const dailyGoalMins = Math.max(30, Math.round(settings.dailyGoalHours * 60));
  const dailyGoalPct = Math.min(100, Math.round((todayMins / dailyGoalMins) * 100));

  // 13-week (91-day) heatmap
  const heatmapWeeks = useMemo(() => {
    const minsByDate = new Map<string, number>();
    for (const s of sessions) {
      minsByDate.set(s.dateStr, (minsByDate.get(s.dateStr) ?? 0) + s.duration);
    }
    const thisMonday = startOfIsoWeek(today);
    const startMonday = addDays(thisMonday, -12 * 7);
    const weeks: { iso: string; mins: number; future: boolean }[][] = [];
    for (let w = 0; w < 13; w++) {
      const col: { iso: string; mins: number; future: boolean }[] = [];
      for (let d = 0; d < 7; d++) {
        const dt = addDays(startMonday, w * 7 + d);
        const iso = toIsoDate(dt);
        col.push({
          iso,
          mins: minsByDate.get(iso) ?? 0,
          future: iso > todayIso,
        });
      }
      weeks.push(col);
    }
    return weeks;
  }, [sessions, today, todayIso]);

  // Recent 30 sessions
  const recentSessions = useMemo(
    () =>
      [...sessions]
        .sort((a, b) => b.completedAt - a.completedAt)
        .slice(0, 30),
    [sessions],
  );

  const cellOpacity = (mins: number, future: boolean) => {
    if (future) return "bg-[var(--surface-elevated)]/30";
    if (mins <= 0) return "bg-[var(--surface-elevated)]";
    const ratio = mins / dailyGoalMins;
    if (ratio < 0.25) return "bg-[var(--fg)]/20";
    if (ratio < 0.5) return "bg-[var(--fg)]/45";
    if (ratio < 0.85) return "bg-[var(--fg)]/72";
    return "bg-[var(--fg)]";
  };

  return (
    <Tooltip.Provider delay={80} closeDelay={40}>
      <div className="flex h-full w-full flex-col gap-4 overflow-y-auto pr-1">
        {/* Top Toolbar: Period Segmented Control + Stationary Date Stepper */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="relative flex items-center gap-0.5 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
            {PERIODS.map((p) => {
              const active = period === p.id;
              return (
                <button
                  key={p.id}
                  onClick={() => {
                    setPeriod(p.id);
                    setOffset(0);
                  }}
                  className={cn(
                    "relative z-10 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors",
                    active
                      ? "text-[var(--primary-fg)]"
                      : "text-[var(--fg-muted)] hover:text-[var(--fg)]",
                  )}
                >
                  {active && (
                    <motion.span
                      layoutId="reports-period-pill"
                      transition={SPRING}
                      className="absolute inset-0 -z-10 rounded-lg bg-[var(--primary)]"
                    />
                  )}
                  {p.label}
                </button>
              );
            })}
          </div>

          <div className="flex items-center gap-2">
            <AnimatePresence>
              {period !== "all" && offset !== 0 && (
                <motion.button
                  initial={{ opacity: 0, width: 0 }}
                  animate={{ opacity: 1, width: "auto" }}
                  exit={{ opacity: 0, width: 0 }}
                  onClick={() => setOffset(0)}
                  className="overflow-hidden whitespace-nowrap rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 py-1 text-xs font-medium text-[var(--fg)] hover:bg-[var(--surface-elevated)]"
                >
                  {period === "daily"
                    ? "Today"
                    : period === "weekly"
                      ? "This week"
                      : "This month"}
                </motion.button>
              )}
            </AnimatePresence>

            {period !== "all" && (
              <div className="flex items-center gap-1">
                <motion.button
                  whileTap={{ scale: 0.9 }}
                  onClick={() => setOffset((o) => o - 1)}
                  className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)]"
                >
                  <ChevronLeft className="h-3.5 w-3.5" />
                </motion.button>
                <motion.button
                  whileTap={{ scale: 0.9 }}
                  disabled={offset >= 0}
                  onClick={() => setOffset((o) => Math.min(0, o + 1))}
                  className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)] disabled:opacity-35"
                >
                  <ChevronRight className="h-3.5 w-3.5" />
                </motion.button>
              </div>
            )}

            <span className="min-w-[130px] text-right text-xs font-medium text-[var(--fg-muted)]">
              {report.rangeLabel}
            </span>
          </div>
        </div>

        {/* 3 Aligned KPI Cards (No Current Streak) */}
        <div className="grid grid-cols-3 gap-3">
          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4">
            <div className="text-[11px] font-medium text-[var(--fg-muted)]">
              Total focus time
            </div>
            <div className="mt-1.5 tabular-nums text-2xl font-semibold tracking-tight">
              {formatHoursMinutes(report.totalMins)}
            </div>
            <div className="mt-1 text-[11px] text-[var(--fg-muted)]">
              {report.rangeLabel}
            </div>
          </div>

          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4">
            <div className="text-[11px] font-medium text-[var(--fg-muted)]">
              Sessions
            </div>
            <div className="mt-1.5 tabular-nums text-2xl font-semibold tracking-tight">
              {report.sessionCount.toLocaleString()}
            </div>
            <div className="mt-1 text-[11px] text-[var(--fg-muted)]">
              {report.avgMins > 0 ? `Avg ${report.avgMins}m / session` : "No sessions yet"}
            </div>
          </div>

          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4">
            <div className="flex items-center justify-between text-[11px] font-medium text-[var(--fg-muted)]">
              <span>Daily goal</span>
              <span className="tabular-nums">{dailyGoalPct}%</span>
            </div>
            <div className="mt-1.5 tabular-nums text-2xl font-semibold tracking-tight">
              {formatHoursMinutes(todayMins)}
              <span className="ml-1.5 text-xs font-normal text-[var(--fg-muted)]">
                / {settings.dailyGoalHours}h
              </span>
            </div>
            <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[var(--surface-elevated)]">
              <motion.div
                className="h-full rounded-full bg-[var(--fg)]"
                animate={{ width: `${dailyGoalPct}%` }}
                transition={{ duration: 0.35, ease: "easeOut" }}
              />
            </div>
          </div>
        </div>

        {/* Charts Row: Stacked Bar Chart + 13-Week Heatmap */}
        <div className="grid grid-cols-1 gap-3 lg:grid-cols-5">
          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4 lg:col-span-3">
            <div className="mb-3 flex items-center justify-between">
              <span className="text-xs font-semibold">Focus distribution</span>
              <span className="text-[11px] text-[var(--fg-muted)]">
                Minutes by category
              </span>
            </div>
            <div className="h-52 w-full">
              {report.totalMins === 0 ? (
                <div className="flex h-full items-center justify-center text-xs text-[var(--fg-muted)]">
                  No focus sessions in this period
                </div>
              ) : (
                <ResponsiveContainer width="100%" height="100%">
                  <BarChart
                    data={report.chartData}
                    margin={{ top: 6, right: 6, left: -24, bottom: 0 }}
                  >
                    <XAxis
                      dataKey="label"
                      tick={{ fontSize: 10, fill: "var(--fg-muted)" }}
                      axisLine={false}
                      tickLine={false}
                    />
                    <YAxis
                      tick={{ fontSize: 10, fill: "var(--fg-muted)" }}
                      axisLine={false}
                      tickLine={false}
                    />
                    <RechartsTooltip
                      cursor={{ fill: "var(--surface-elevated)", opacity: 0.5 }}
                      contentStyle={{
                        backgroundColor: "var(--bg)",
                        borderColor: "var(--border)",
                        borderRadius: 12,
                        fontSize: 11,
                        color: "var(--fg)",
                      }}
                      formatter={(value: number, name: string) => {
                        const cat = report.categories.find(
                          (c) => c.key === name,
                        );
                        return [
                          formatHoursMinutes(Number(value)),
                          cat?.name ?? "Uncategorized",
                        ];
                      }}
                    />
                    {report.categories.map((cat) => (
                      <Bar
                        key={cat.key}
                        dataKey={cat.key}
                        stackId="a"
                        fill={cat.color}
                        radius={[2, 2, 0, 0]}
                        maxBarSize={28}
                      />
                    ))}
                  </BarChart>
                </ResponsiveContainer>
              )}
            </div>
          </div>

          {/* 13-Week Activity Heatmap with Base UI Tooltip (Zero Clipping) */}
          <div className="flex flex-col justify-between rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4 lg:col-span-2">
            <div className="mb-3 flex items-center justify-between">
              <span className="text-xs font-semibold">Activity heatmap</span>
              <span className="text-[11px] text-[var(--fg-muted)]">
                Last 13 weeks
              </span>
            </div>

            <div className="grid grid-cols-13 gap-1">
              {heatmapWeeks.map((week, wi) => (
                <div key={wi} className="flex flex-col gap-1">
                  {week.map((cell) => (
                    <Tooltip.Root key={cell.iso}>
                      <Tooltip.Trigger
                        render={
                          <div
                            className={cn(
                              "aspect-square w-full rounded-[4px] transition-transform hover:scale-115",
                              cellOpacity(cell.mins, cell.future),
                            )}
                          />
                        }
                      />
                      <Tooltip.Portal>
                        <Tooltip.Positioner sideOffset={6}>
                          <Tooltip.Popup className="z-50 rounded-lg border border-[var(--border)] bg-[var(--bg)] px-2.5 py-1.5 text-[11px] text-[var(--fg)] shadow-lg transition-[opacity,transform] duration-100 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
                            <div className="font-medium">
                              {formatShortDate(cell.iso)}
                            </div>
                            <div className="text-[var(--fg-muted)]">
                              {cell.future
                                ? "Upcoming"
                                : cell.mins > 0
                                  ? formatHoursMinutes(cell.mins)
                                  : "No sessions"}
                            </div>
                          </Tooltip.Popup>
                        </Tooltip.Positioner>
                      </Tooltip.Portal>
                    </Tooltip.Root>
                  ))}
                </div>
              ))}
            </div>

            <div className="mt-3 flex items-center justify-end gap-1.5 text-[10px] text-[var(--fg-muted)]">
              <span>Less</span>
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--surface-elevated)]" />
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--fg)]/20" />
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--fg)]/45" />
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--fg)]/72" />
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--fg)]" />
              <span>More</span>
            </div>
          </div>
        </div>

        {/* Bottom Row: Category Breakdown + Recent Sessions */}
        <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4">
            <div className="mb-3 text-xs font-semibold">Categories</div>
            {report.categories.length === 0 ? (
              <p className="py-6 text-center text-xs text-[var(--fg-muted)]">
                No category data in this period
              </p>
            ) : (
              <div className="space-y-2.5">
                {report.categories.map((cat) => (
                  <div key={cat.key} className="space-y-1">
                    <div className="flex items-center justify-between text-xs">
                      <span className="flex items-center gap-2 font-medium">
                        <span
                          className="h-2 w-2 rounded-full"
                          style={{ backgroundColor: cat.color }}
                        />
                        {cat.name}
                      </span>
                      <span className="tabular-nums text-[var(--fg-muted)]">
                        {formatHoursMinutes(cat.mins)} · {cat.pct}%
                      </span>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--surface-elevated)]">
                      <div
                        className="h-full rounded-full transition-all duration-300"
                        style={{
                          width: `${cat.pct}%`,
                          backgroundColor: cat.color,
                        }}
                      />
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4">
            <div className="mb-3 flex items-center justify-between">
              <span className="text-xs font-semibold">Recent sessions</span>
              <span className="text-[11px] text-[var(--fg-muted)]">
                Latest {recentSessions.length}
              </span>
            </div>
            {recentSessions.length === 0 ? (
              <p className="py-6 text-center text-xs text-[var(--fg-muted)]">
                Completed focus sessions will appear here
              </p>
            ) : (
              <div className="max-h-56 space-y-1 overflow-y-auto pr-1">
                {recentSessions.map((s) => {
                  const proj = s.projectId
                    ? projectMap.get(s.projectId)
                    : undefined;
                  const timeStr = new Date(s.completedAt).toLocaleTimeString(
                    undefined,
                    { hour: "2-digit", minute: "2-digit" },
                  );
                  return (
                    <div
                      key={s.id}
                      className="flex items-center justify-between rounded-xl px-2.5 py-1.5 text-xs hover:bg-[var(--surface-elevated)]/60"
                    >
                      <div className="flex min-w-0 items-center gap-2">
                        <span
                          className="h-2 w-2 shrink-0 rounded-full"
                          style={{ backgroundColor: proj?.color ?? "#737373" }}
                        />
                        <span className="truncate font-medium">
                          {proj?.name ?? "Focus"}
                        </span>
                        <span className="text-[11px] text-[var(--fg-muted)]">
                          {formatShortDate(s.dateStr)} · {timeStr}
                        </span>
                      </div>
                      <span className="shrink-0 tabular-nums text-[11px] font-medium text-[var(--fg-muted)]">
                        {s.duration}m
                      </span>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      </div>
    </Tooltip.Provider>
  );
}
