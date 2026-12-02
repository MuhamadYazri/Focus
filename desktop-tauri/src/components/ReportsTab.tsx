import { useEffect, useMemo, useState, type SVGProps } from "react";
import { Tooltip } from "@base-ui/react/tooltip";
import { AnimatePresence, motion } from "motion/react";
import { ChevronLeft, ChevronRight, TrendingDown, TrendingUp } from "lucide-react";
import {
  Bar,
  BarChart,
  PolarAngleAxis,
  RadialBar,
  RadialBarChart,
  ResponsiveContainer,
  Tooltip as RechartsTooltip,
  XAxis,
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

function formatFullDate(iso: string): string {
  const [y, m, d] = iso.split("-").map(Number);
  if (!y || !m || !d) return iso;
  return new Date(y, m - 1, d).toLocaleDateString(undefined, {
    weekday: "short",
    month: "short",
    day: "numeric",
    year: "numeric",
  });
}

function formatMonthLabel(year: number, monthIdx: number): string {
  return new Date(year, monthIdx, 1).toLocaleDateString(undefined, {
    month: "short",
    year: "numeric",
  });
}

/** ReUI c-chart-7 custom gradient rounded bar shape (no heavy animation). */
function GradientBarShape(
  props: SVGProps<SVGRectElement> & {
    payload?: { total?: number };
  },
) {
  const x = Number(props.x ?? 0);
  const y = Number(props.y ?? 0);
  const width = Math.max(0, Number(props.width ?? 0));
  const height = Math.max(0, Number(props.height ?? 0));
  if (height <= 0 || width <= 0) return null;

  return (
    <rect
      x={x}
      y={y}
      width={width}
      height={height}
      rx={6}
      ry={6}
      stroke="none"
      fill="url(#focus-bar-gradient)"
    />
  );
}

interface BarBucket {
  key: string;
  label: string;
  tooltipTitle: string;
  total: number;
  breakdown: { name: string; color: string; mins: number }[];
}

export function ReportsTab({ sessions, projects, settings }: ReportsTabProps) {
  const [period, setPeriod] = useState<ReportPeriod>("weekly");
  const [offset, setOffset] = useState(0);
  const [isWide, setIsWide] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= 980 : true,
  );

  useEffect(() => {
    const onResize = () => setIsWide(window.innerWidth >= 980);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  const projectMap = useMemo(() => {
    const map = new Map<string, ProjectItem>();
    for (const p of projects) map.set(p.id, p);
    return map;
  }, [projects]);

  const today = useMemo(() => {
    const now = new Date();
    return new Date(now.getFullYear(), now.getMonth(), now.getDate());
  }, []);
  const todayIso = useMemo(() => toIsoDate(today), [today]);

  // Compute filtered sessions, previous-period delta, bar buckets, and radial category rings
  const report = useMemo(() => {
    let rangeLabel = "All time";
    let filtered: SessionItem[] = [];
    let prevTotalMins: number | null = null;
    const rawBuckets: {
      key: string;
      label: string;
      tooltipTitle: string;
      byCat: Map<string, number>;
    }[] = [];

    if (period === "daily") {
      const target = addDays(today, offset);
      const iso = toIsoDate(target);
      const prevIso = toIsoDate(addDays(target, -1));
      rangeLabel =
        offset === 0
          ? `Today · ${formatShortDate(iso)}`
          : formatFullDate(iso);
      filtered = sessions.filter((s) => s.dateStr === iso);
      prevTotalMins = sessions
        .filter((s) => s.dateStr === prevIso)
        .reduce((acc, s) => acc + s.duration, 0);

      for (let h = 0; h < 24; h += 2) {
        const hh = String(h).padStart(2, "0");
        const nextHh = String(h + 2).padStart(2, "0");
        rawBuckets.push({
          key: String(h),
          label: `${hh}h`,
          tooltipTitle: `${hh}:00 – ${nextHh}:00`,
          byCat: new Map(),
        });
      }
      for (const s of filtered) {
        const idx = Math.floor(new Date(s.completedAt).getHours() / 2);
        const cat = s.projectId || UNCAT_KEY;
        const b = rawBuckets[idx];
        if (b) b.byCat.set(cat, (b.byCat.get(cat) ?? 0) + s.duration);
      }
    } else if (period === "weekly") {
      const monday = addDays(startOfIsoWeek(today), offset * 7);
      const sunday = addDays(monday, 6);
      const startIso = toIsoDate(monday);
      const endIso = toIsoDate(sunday);
      const prevStartIso = toIsoDate(addDays(monday, -7));
      const prevEndIso = toIsoDate(addDays(monday, -1));

      rangeLabel = `${formatShortDate(startIso)} – ${formatShortDate(endIso)}`;
      filtered = sessions.filter(
        (s) => s.dateStr >= startIso && s.dateStr <= endIso,
      );
      prevTotalMins = sessions
        .filter((s) => s.dateStr >= prevStartIso && s.dateStr <= prevEndIso)
        .reduce((acc, s) => acc + s.duration, 0);

      const dayNames = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
      for (let i = 0; i < 7; i++) {
        const dt = addDays(monday, i);
        const iso = toIsoDate(dt);
        rawBuckets.push({
          key: iso,
          label: dayNames[i],
          tooltipTitle: formatFullDate(iso),
          byCat: new Map(),
        });
      }
      const bMap = new Map(rawBuckets.map((b) => [b.key, b]));
      for (const s of filtered) {
        const b = bMap.get(s.dateStr);
        if (b) {
          const cat = s.projectId || UNCAT_KEY;
          b.byCat.set(cat, (b.byCat.get(cat) ?? 0) + s.duration);
        }
      }
    } else if (period === "monthly") {
      const ref = new Date(today.getFullYear(), today.getMonth() + offset, 1);
      const year = ref.getFullYear();
      const month = ref.getMonth();
      const daysInMonth = new Date(year, month + 1, 0).getDate();
      const prefix = `${year}-${String(month + 1).padStart(2, "0")}`;

      const prevRef = new Date(year, month - 1, 1);
      const prevPrefix = `${prevRef.getFullYear()}-${String(prevRef.getMonth() + 1).padStart(2, "0")}`;

      rangeLabel = formatMonthLabel(year, month);
      filtered = sessions.filter((s) => s.dateStr.startsWith(prefix));
      prevTotalMins = sessions
        .filter((s) => s.dateStr.startsWith(prevPrefix))
        .reduce((acc, s) => acc + s.duration, 0);

      for (let d = 1; d <= daysInMonth; d++) {
        const iso = `${prefix}-${String(d).padStart(2, "0")}`;
        rawBuckets.push({
          key: iso,
          label: d === 1 || d % 5 === 0 || d === daysInMonth ? String(d) : "",
          tooltipTitle: formatFullDate(iso),
          byCat: new Map(),
        });
      }
      const bMap = new Map(rawBuckets.map((b) => [b.key, b]));
      for (const s of filtered) {
        const b = bMap.get(s.dateStr);
        if (b) {
          const cat = s.projectId || UNCAT_KEY;
          b.byCat.set(cat, (b.byCat.get(cat) ?? 0) + s.duration);
        }
      }
    } else {
      filtered = sessions;
      for (let i = 11; i >= 0; i--) {
        const d = new Date(today.getFullYear(), today.getMonth() - i, 1);
        const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
        const label = d.toLocaleDateString(undefined, { month: "short" });
        rawBuckets.push({
          key,
          label,
          tooltipTitle: formatMonthLabel(d.getFullYear(), d.getMonth()),
          byCat: new Map(),
        });
      }
      const bMap = new Map(rawBuckets.map((b) => [b.key, b]));
      for (const s of filtered) {
        const b = bMap.get(s.dateStr.slice(0, 7));
        if (b) {
          const cat = s.projectId || UNCAT_KEY;
          b.byCat.set(cat, (b.byCat.get(cat) ?? 0) + s.duration);
        }
      }
    }

    const totalMins = filtered.reduce((acc, s) => acc + s.duration, 0);
    const deltaPct =
      prevTotalMins !== null && prevTotalMins > 0
        ? Math.round(((totalMins - prevTotalMins) / prevTotalMins) * 100)
        : null;

    const barData: BarBucket[] = rawBuckets.map((b) => {
      let total = 0;
      const breakdown: { name: string; color: string; mins: number }[] = [];
      for (const [cat, mins] of b.byCat.entries()) {
        total += mins;
        const proj = cat === UNCAT_KEY ? undefined : projectMap.get(cat);
        breakdown.push({
          name: proj?.name ?? "Uncategorized",
          color: proj?.color ?? "#737373",
          mins,
        });
      }
      breakdown.sort((a, z) => z.mins - a.mins);
      return {
        key: b.key,
        label: b.label,
        tooltipTitle: b.tooltipTitle,
        total,
        breakdown,
      };
    });

    // Categories for ReUI c-chart-25 RadialBarChart
    const catTotals = new Map<string, number>();
    for (const s of filtered) {
      const cat = s.projectId || UNCAT_KEY;
      catTotals.set(cat, (catTotals.get(cat) ?? 0) + s.duration);
    }

    const categories = [...catTotals.entries()]
      .sort((a, b) => b[1] - a[1])
      .map(([k, mins], idx) => {
        const proj = k === UNCAT_KEY ? undefined : projectMap.get(k);
        const pct = totalMins > 0 ? Math.round((mins / totalMins) * 100) : 0;
        const safeId = `cat-${idx}`;
        return {
          key: k,
          safeId,
          name: proj?.name ?? "Uncategorized",
          color: proj?.color ?? "#737373",
          mins,
          pct,
          fill: `url(#radial-${safeId})`,
        };
      });

    // RadialBarChart draws inner -> outer, so reverse top 6 so largest is outermost
    const radialData = [...categories.slice(0, 6)].reverse();

    return {
      rangeLabel,
      totalMins,
      deltaPct,
      sessionCount: filtered.length,
      avgMins:
        filtered.length > 0 ? Math.round(totalMins / filtered.length) : 0,
      barData,
      categories,
      radialData,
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
  const dailyGoalPct = Math.min(
    100,
    Math.round((todayMins / dailyGoalMins) * 100),
  );

  // Shadcn Heatmap Calendar: responsive 52 weeks (wide) / 26 weeks (compact) fitting viewport width
  const heatmap = useMemo(() => {
    const statsByDate = new Map<string, { mins: number; count: number }>();
    for (const s of sessions) {
      const prev = statsByDate.get(s.dateStr) ?? { mins: 0, count: 0 };
      prev.mins += s.duration;
      prev.count += 1;
      statsByDate.set(s.dateStr, prev);
    }

    const numWeeks = isWide ? 52 : 26;
    const thisMonday = startOfIsoWeek(today);
    const startMonday = addDays(thisMonday, -(numWeeks - 1) * 7);
    const weeks: {
      iso: string;
      mins: number;
      count: number;
      future: boolean;
    }[][] = [];
    const monthLabels: { weekIndex: number; label: string }[] = [];
    let lastMonth = -1;
    let activeDays = 0;
    let windowSessions = 0;

    for (let w = 0; w < numWeeks; w++) {
      const weekStart = addDays(startMonday, w * 7);
      const m = weekStart.getMonth();
      if (m !== lastMonth) {
        monthLabels.push({
          weekIndex: w,
          label: weekStart.toLocaleDateString(undefined, { month: "short" }),
        });
        lastMonth = m;
      }

      const col: {
        iso: string;
        mins: number;
        count: number;
        future: boolean;
      }[] = [];
      for (let d = 0; d < 7; d++) {
        const dt = addDays(startMonday, w * 7 + d);
        const iso = toIsoDate(dt);
        const st = statsByDate.get(iso) ?? { mins: 0, count: 0 };
        const future = iso > todayIso;
        if (!future && st.mins > 0) {
          activeDays += 1;
          windowSessions += st.count;
        }
        col.push({ iso, mins: st.mins, count: st.count, future });
      }
      weeks.push(col);
    }

    return { numWeeks, weeks, monthLabels, activeDays, windowSessions };
  }, [sessions, today, todayIso, isWide]);

  const recentSessions = useMemo(
    () =>
      [...sessions]
        .sort((a, b) => b.completedAt - a.completedAt)
        .slice(0, 30),
    [sessions],
  );

  const heatmapCellClass = (mins: number, future: boolean) => {
    if (future) return "bg-transparent border border-dashed border-[var(--border)]/50";
    if (mins <= 0) return "bg-[var(--surface-elevated)]";
    const ratio = mins / dailyGoalMins;
    if (ratio < 0.25) return "bg-[var(--fg)]/20";
    if (ratio < 0.5) return "bg-[var(--fg)]/45";
    if (ratio < 0.85) return "bg-[var(--fg)]/75";
    return "bg-[var(--fg)]";
  };

  return (
    <Tooltip.Provider delay={60} closeDelay={30}>
      <div className="flex h-full w-full flex-col gap-4 overflow-y-auto pr-1">
        {/* Top Toolbar */}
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

        {/* 3 Aligned KPI Cards */}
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
              {report.avgMins > 0
                ? `Avg ${report.avgMins}m / session`
                : "No sessions yet"}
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
              <div
                className="h-full rounded-full bg-[var(--fg)] transition-all duration-200"
                style={{ width: `${dailyGoalPct}%` }}
              />
            </div>
          </div>
        </div>

        {/* Row 2: ReUI c-chart-7 Gradient Bar Chart + ReUI c-chart-25 Radial Category Chart */}
        <div className="grid grid-cols-1 gap-3 lg:grid-cols-12">
          {/* ReUI c-chart-7 Gradient Bar Chart (no excessive animation) */}
          <div className="flex flex-col rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4 lg:col-span-7">
            <div className="mb-3 flex items-start justify-between gap-2">
              <div>
                <div className="flex items-center gap-2">
                  <span className="text-xs font-semibold">Focus activity</span>
                  {report.deltaPct !== null && (
                    <span
                      className={cn(
                        "inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] font-medium tabular-nums",
                        report.deltaPct >= 0
                          ? "bg-[#10b981]/12 text-[#10b981]"
                          : "bg-[#ef4444]/12 text-[#ef4444]",
                      )}
                    >
                      {report.deltaPct >= 0 ? (
                        <TrendingUp className="h-2.5 w-2.5" />
                      ) : (
                        <TrendingDown className="h-2.5 w-2.5" />
                      )}
                      {report.deltaPct >= 0 ? "+" : ""}
                      {report.deltaPct}%
                    </span>
                  )}
                </div>
                <p className="mt-0.5 text-[11px] text-[var(--fg-muted)]">
                  Focus minutes across {report.rangeLabel}
                </p>
              </div>
              <span className="tabular-nums text-xs font-semibold text-[var(--fg)]">
                {formatHoursMinutes(report.totalMins)}
              </span>
            </div>

            <div className="h-60 w-full flex-1">
              {report.totalMins === 0 ? (
                <div className="flex h-full items-center justify-center text-xs text-[var(--fg-muted)]">
                  No focus sessions in this period
                </div>
              ) : (
                <ResponsiveContainer width="100%" height="100%">
                  <BarChart
                    data={report.barData}
                    margin={{ top: 14, right: 8, bottom: 4, left: 8 }}
                    barCategoryGap="15%"
                  >
                    <defs>
                      <linearGradient
                        id="focus-bar-gradient"
                        x1="0"
                        y1="0"
                        x2="0"
                        y2="1"
                      >
                        <stop
                          offset="0%"
                          stopColor="var(--fg)"
                          stopOpacity={0.82}
                        />
                        <stop
                          offset="55%"
                          stopColor="var(--fg)"
                          stopOpacity={0.42}
                        />
                        <stop
                          offset="100%"
                          stopColor="var(--fg)"
                          stopOpacity={0.14}
                        />
                      </linearGradient>
                    </defs>
                    <XAxis
                      dataKey="label"
                      tickLine={false}
                      axisLine={false}
                      tickMargin={8}
                      tick={{ fontSize: 10, fill: "var(--fg-muted)" }}
                    />
                    <RechartsTooltip
                      cursor={{ fill: "var(--surface-elevated)", opacity: 0.35 }}
                      content={({ active, payload }) => {
                        if (!active || !payload?.length) return null;
                        const bucket = payload[0].payload as BarBucket;
                        return (
                          <div className="min-w-44 rounded-xl border border-[var(--border)] bg-[var(--bg)] p-2.5 text-xs shadow-xl">
                            <div className="mb-1.5 flex items-center justify-between border-b border-[var(--border)]/70 pb-1.5">
                              <span className="font-medium text-[var(--fg)]">
                                {bucket.tooltipTitle}
                              </span>
                              <span className="tabular-nums font-semibold text-[var(--fg)]">
                                {formatHoursMinutes(bucket.total)}
                              </span>
                            </div>
                            {bucket.breakdown.length === 0 ? (
                              <div className="text-[11px] text-[var(--fg-muted)]">
                                No sessions
                              </div>
                            ) : (
                              <div className="space-y-1">
                                {bucket.breakdown.slice(0, 5).map((item) => (
                                  <div
                                    key={item.name}
                                    className="flex items-center justify-between gap-3 text-[11px]"
                                  >
                                    <span className="flex items-center gap-1.5 text-[var(--fg-muted)]">
                                      <span
                                        className="h-2 w-2 shrink-0 rounded-[3px]"
                                        style={{ backgroundColor: item.color }}
                                      />
                                      <span className="truncate">
                                        {item.name}
                                      </span>
                                    </span>
                                    <span className="tabular-nums font-medium text-[var(--fg)]">
                                      {formatHoursMinutes(item.mins)}
                                    </span>
                                  </div>
                                ))}
                              </div>
                            )}
                          </div>
                        );
                      }}
                    />
                    <Bar
                      dataKey="total"
                      isAnimationActive={false}
                      shape={<GradientBarShape />}
                    />
                  </BarChart>
                </ResponsiveContainer>
              )}
            </div>
          </div>

          {/* ReUI c-chart-25 Radial Categories Chart */}
          <div className="flex flex-col rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4 lg:col-span-5">
            <div className="mb-1">
              <div className="text-xs font-semibold">Category share</div>
              <p className="mt-0.5 text-[11px] text-[var(--fg-muted)]">
                Top categories by focus share
              </p>
            </div>

            {report.radialData.length === 0 ? (
              <div className="flex h-60 items-center justify-center text-xs text-[var(--fg-muted)]">
                No category data in this period
              </div>
            ) : (
              <div className="flex flex-1 flex-col items-center justify-between">
                <div className="h-52 w-full">
                  <ResponsiveContainer width="100%" height="100%">
                    <RadialBarChart
                      data={report.radialData}
                      innerRadius="28%"
                      outerRadius="96%"
                      barSize={14}
                      startAngle={90}
                      endAngle={-270}
                    >
                      <defs>
                        {report.radialData.map((cat) => (
                          <linearGradient
                            key={cat.safeId}
                            id={`radial-${cat.safeId}`}
                            x1="0"
                            y1="0"
                            x2="1"
                            y2="0"
                          >
                            <stop
                              offset="0%"
                              stopColor={cat.color}
                              stopOpacity={0.55}
                            />
                            <stop
                              offset="100%"
                              stopColor={cat.color}
                              stopOpacity={1}
                            />
                          </linearGradient>
                        ))}
                      </defs>
                      <PolarAngleAxis
                        type="number"
                        domain={[0, 100]}
                        angleAxisId={0}
                        tick={false}
                      />
                      <RechartsTooltip
                        content={({ active, payload }) => {
                          if (!active || !payload?.length) return null;
                          const item = payload[0].payload as (typeof report.radialData)[number];
                          return (
                            <div className="min-w-40 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3 py-2 text-xs shadow-xl">
                              <div className="flex items-center justify-between gap-3">
                                <span className="flex items-center gap-1.5 text-[var(--fg-muted)]">
                                  <span
                                    className="h-2.5 w-2.5 shrink-0 rounded-[3px]"
                                    style={{ backgroundColor: item.color }}
                                  />
                                  <span>{item.name}</span>
                                </span>
                                <span className="tabular-nums font-semibold text-[var(--fg)]">
                                  {item.pct}%
                                </span>
                              </div>
                              <div className="mt-1 text-[11px] text-[var(--fg-muted)]">
                                {formatHoursMinutes(item.mins)}
                              </div>
                            </div>
                          );
                        }}
                      />
                      <RadialBar
                        dataKey="pct"
                        isAnimationActive={false}
                        background={{ fill: "var(--surface-elevated)" }}
                        cornerRadius={10}
                      />
                    </RadialBarChart>
                  </ResponsiveContainer>
                </div>

                {/* Compact Legend */}
                <div className="mt-1 grid w-full grid-cols-2 gap-x-3 gap-y-1.5 border-t border-[var(--border)]/70 pt-2.5">
                  {report.categories.slice(0, 6).map((cat) => (
                    <div
                      key={cat.key}
                      className="flex items-center justify-between gap-2 text-[11px]"
                    >
                      <span className="flex min-w-0 items-center gap-1.5">
                        <span
                          className="h-2 w-2 shrink-0 rounded-[3px]"
                          style={{ backgroundColor: cat.color }}
                        />
                        <span className="truncate text-[var(--fg)]">
                          {cat.name}
                        </span>
                      </span>
                      <span className="shrink-0 tabular-nums text-[var(--fg-muted)]">
                        {formatHoursMinutes(cat.mins)} · {cat.pct}%
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </div>

        {/* Row 3: Shadcn Heatmap Calendar (Responsive 52w / 26w) */}
        <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-4">
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="text-xs font-semibold">Activity calendar</div>
              <p className="mt-0.5 text-[11px] text-[var(--fg-muted)]">
                {heatmap.activeDays} active days ·{" "}
                {heatmap.windowSessions.toLocaleString()} sessions in the last{" "}
                {heatmap.numWeeks === 52 ? "12 months" : "6 months"}
              </p>
            </div>

            <div className="flex items-center gap-1.5 text-[10px] text-[var(--fg-muted)]">
              <span>Less</span>
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--surface-elevated)]" />
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--fg)]/20" />
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--fg)]/45" />
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--fg)]/75" />
              <span className="h-2.5 w-2.5 rounded-[3px] bg-[var(--fg)]" />
              <span>More</span>
            </div>
          </div>

          <div className="w-full">
            {/* Month Header Row */}
            <div
              className="mb-1.5 grid pl-8 text-[10px] text-[var(--fg-muted)]"
              style={{
                gridTemplateColumns: `repeat(${heatmap.numWeeks}, minmax(0, 1fr))`,
              }}
            >
              {heatmap.weeks.map((_, wi) => {
                const found = heatmap.monthLabels.find(
                  (m) => m.weekIndex === wi,
                );
                return (
                  <div key={wi} className="overflow-visible whitespace-nowrap text-left">
                    {found ? found.label : ""}
                  </div>
                );
              })}
            </div>

            {/* Weekday Axis + Responsive Calendar Grid */}
            <div className="flex gap-2">
              <div className="grid w-6 shrink-0 grid-rows-7 gap-1 text-[10px] text-[var(--fg-muted)]">
                <span className="flex items-center">Mon</span>
                <span />
                <span className="flex items-center">Wed</span>
                <span />
                <span className="flex items-center">Fri</span>
                <span />
                <span />
              </div>

              <div
                className="grid flex-1 gap-[3px]"
                style={{
                  gridTemplateColumns: `repeat(${heatmap.numWeeks}, minmax(0, 1fr))`,
                }}
              >
                {heatmap.weeks.map((week, wi) => (
                  <div key={wi} className="grid grid-rows-7 gap-[3px]">
                      {week.map((cell) => (
                        <Tooltip.Root key={cell.iso}>
                          <Tooltip.Trigger
                            render={
                              <div
                                className={cn(
                                  "aspect-square w-full rounded-[3px] transition-transform duration-100 hover:scale-115 hover:ring-1 hover:ring-[var(--fg)]/60",
                                  heatmapCellClass(cell.mins, cell.future),
                                )}
                              />
                            }
                          />
                          <Tooltip.Portal>
                            <Tooltip.Positioner sideOffset={6}>
                              <Tooltip.Popup className="z-50 rounded-lg border border-[var(--border)] bg-[var(--bg)] px-2.5 py-1.5 text-[11px] text-[var(--fg)] shadow-lg transition-[opacity,transform] duration-100 data-[starting-style]:scale-95 data-[starting-style]:opacity-0 data-[ending-style]:scale-95 data-[ending-style]:opacity-0">
                                <div className="font-medium">
                                  {formatFullDate(cell.iso)}
                                </div>
                                <div className="text-[var(--fg-muted)]">
                                  {cell.future
                                    ? "Upcoming"
                                    : cell.mins > 0
                                      ? `${formatHoursMinutes(cell.mins)} · ${cell.count} ${cell.count === 1 ? "session" : "sessions"}`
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
              </div>
            </div>
        </div>

        {/* Row 4: Recent Sessions */}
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
            <div className="grid max-h-56 grid-cols-1 gap-1.5 overflow-y-auto pr-1 md:grid-cols-2">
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
                    className="flex items-center justify-between rounded-xl border border-[var(--border)]/60 bg-[var(--bg)]/60 px-3 py-2 text-xs hover:bg-[var(--surface-elevated)]/60"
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
    </Tooltip.Provider>
  );
}
