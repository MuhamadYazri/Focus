import { memo, useEffect, useMemo, useRef, useState, type SVGProps } from "react";
import { AnimatePresence, motion } from "motion/react";
import { ChevronLeft, ChevronRight, TrendingDown, TrendingUp } from "lucide-react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  PolarAngleAxis,
  RadialBar,
  RadialBarChart,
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

const SHORT_DATE_FMT = new Intl.DateTimeFormat(undefined, {
  month: "short",
  day: "numeric",
});
const FULL_DATE_FMT = new Intl.DateTimeFormat(undefined, {
  weekday: "short",
  month: "short",
  day: "numeric",
  year: "numeric",
});
const MONTH_FMT = new Intl.DateTimeFormat(undefined, {
  month: "short",
  year: "numeric",
});
const TIME_FMT = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit",
  minute: "2-digit",
});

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
  const day = copy.getDay();
  const diff = day === 0 ? -6 : 1 - day;
  copy.setDate(copy.getDate() + diff);
  return copy;
}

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
  return SHORT_DATE_FMT.format(new Date(y, m - 1, d));
}

function formatFullDate(iso: string): string {
  const [y, m, d] = iso.split("-").map(Number);
  if (!y || !m || !d) return iso;
  return FULL_DATE_FMT.format(new Date(y, m - 1, d));
}

function formatMonthLabel(year: number, monthIdx: number): string {
  return MONTH_FMT.format(new Date(year, monthIdx, 1));
}

function formatYAxisTick(mins: number): string {
  if (mins <= 0) return "0h";
  if (mins < 60) return `${Math.round(mins)}m`;
  const hours = mins / 60;
  return Number.isInteger(hours) ? `${hours}h` : `${hours.toFixed(1)}h`;
}

function diffIsoDays(baseDate: Date, targetIso: string): number {
  const [y, m, d] = targetIso.split("-").map(Number);
  if (!y || !m || !d) return 0;
  const target = new Date(y, m - 1, d);
  const msPerDay = 86_400_000;
  return Math.round((target.getTime() - baseDate.getTime()) / msPerDay);
}

function GradientBarShape(rawProps: unknown) {
  const props = rawProps as SVGProps<SVGRectElement>;
  const x = Number(props.x ?? 0);
  const y = Number(props.y ?? 0);
  const width = Math.max(0, Number(props.width ?? 0));
  const height = Math.max(0, Number(props.height ?? 0));
  if (height <= 0 || width <= 0) return <g />;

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

interface HoveredHeatmapCell {
  iso: string;
  mins: number;
  count: number;
  future: boolean;
  x: number;
  y: number;
}

export const ReportsTab = memo(function ReportsTab({
  sessions,
  projects,
  settings,
}: ReportsTabProps) {
  const [period, setPeriod] = useState<ReportPeriod>("weekly");
  const [offset, setOffset] = useState(0);
  const [showAllRecent, setShowAllRecent] = useState(false);
  const [hoveredCell, setHoveredCell] = useState<HoveredHeatmapCell | null>(
    null,
  );
  const heatmapGridRef = useRef<HTMLDivElement>(null);
  const [isWide, setIsWide] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= 980 : true,
  );

  useEffect(() => {
    const mq = window.matchMedia("(min-width: 980px)");
    const onChange = (e: MediaQueryListEvent) => setIsWide(e.matches);
    setIsWide(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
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
        offset === 0 ? `Today · ${formatShortDate(iso)}` : formatFullDate(iso);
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

    const catTotals = new Map<string, number>();
    for (const s of filtered) {
      const cat = s.projectId || UNCAT_KEY;
      catTotals.set(cat, (catTotals.get(cat) ?? 0) + s.duration);
    }

    const sortedCats = [...catTotals.entries()].sort((a, b) => b[1] - a[1]);
    const catTotalSum = sortedCats.reduce((acc, [, mins]) => acc + mins, 0);
    const pcts = (() => {
      if (catTotalSum <= 0) return sortedCats.map(() => 0);
      const exact = sortedCats.map(([, mins]) => (mins / catTotalSum) * 100);
      const floors = exact.map((v) => Math.floor(v));
      let rem = 100 - floors.reduce((a, b) => a + b, 0);
      const order = exact
        .map((v, i) => ({ i, frac: v - floors[i] }))
        .sort((a, b) => b.frac - a.frac);
      for (const { i } of order) {
        if (rem <= 0) break;
        floors[i] += 1;
        rem -= 1;
      }
      return floors;
    })();

    const categories = sortedCats.map(([k, mins], idx) => {
      const proj = k === UNCAT_KEY ? undefined : projectMap.get(k);
      const safeId = `cat-${idx}`;
      return {
        key: k,
        safeId,
        name: proj?.name ?? "Uncategorized",
        color: proj?.color ?? "#737373",
        mins,
        pct: pcts[idx] ?? 0,
        fill: `url(#radial-${safeId})`,
      };
    });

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
        const prevIdx =
          monthLabels.length > 0
            ? monthLabels[monthLabels.length - 1].weekIndex
            : -99;
        if (w - prevIdx >= 3) {
          monthLabels.push({
            weekIndex: w,
            label: weekStart.toLocaleDateString(undefined, { month: "short" }),
          });
        }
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

  const drillToDate = (iso: string) => {
    if (!iso || iso > todayIso) return;
    setPeriod("daily");
    setOffset(Math.min(0, diffIsoDays(today, iso)));
  };

  const canDrillBar = period === "weekly" || period === "monthly";
  const deltaSuffix =
    period === "daily"
      ? "vs prev day"
      : period === "weekly"
        ? "vs prev week"
        : period === "monthly"
          ? "vs prev month"
          : "";
  const activitySubtitle =
    period === "all"
      ? "Monthly focus · last 12 months"
      : canDrillBar
        ? `Click any day to inspect daily sessions · ${report.rangeLabel}`
        : `2-hour focus blocks · ${report.rangeLabel}`;

  const heatmapCellClass = (mins: number, future: boolean) => {
    if (future)
      return "bg-transparent border border-dashed border-[var(--border)]/50";
    if (mins <= 0) return "bg-[var(--surface-elevated)]";
    const ratio = mins / dailyGoalMins;
    if (ratio < 0.25) return "bg-[var(--fg)]/20";
    if (ratio < 0.5) return "bg-[var(--fg)]/45";
    if (ratio < 0.85) return "bg-[var(--fg)]/75";
    return "bg-[var(--fg)]";
  };

  return (
    <div className="h-full w-full overflow-y-auto pr-1 [contain:layout_paint]">
      <div className="mx-auto flex w-full max-w-[1440px] flex-col gap-3.5 pb-4">
        {/* Top Toolbar */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="relative isolate flex items-center gap-1 rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1">
            {PERIODS.map((p) => {
              const active = period === p.id;
              return (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => {
                    setPeriod(p.id);
                    setOffset(0);
                  }}
                  className={cn(
                    "relative z-10 h-8 rounded-lg px-3.5 text-[13.5px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/40",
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

          <div className="flex items-center gap-2.5">
            <AnimatePresence>
              {period !== "all" && offset !== 0 && (
                <motion.button
                  type="button"
                  initial={{ opacity: 0, scale: 0.94 }}
                  animate={{ opacity: 1, scale: 1 }}
                  exit={{ opacity: 0, scale: 0.94 }}
                  transition={{ duration: 0.12 }}
                  onClick={() => setOffset(0)}
                  className="h-8 whitespace-nowrap rounded-lg border border-[var(--border)] bg-[var(--surface)] px-3 text-[13px] font-medium text-[var(--fg)] hover:bg-[var(--surface-elevated)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/40"
                >
                  {period === "daily"
                    ? "Today"
                    : period === "weekly"
                      ? "This week"
                      : "This month"}
                </motion.button>
              )}
            </AnimatePresence>

              <span className="text-right text-[13px] font-medium text-[var(--fg-muted)] tabular-nums">
                {report.rangeLabel}
              </span>

              {period !== "all" && (
                <div className="flex items-center gap-1.5">
                  <motion.button
                    type="button"
                    aria-label="Previous period"
                    whileTap={{ scale: 0.92 }}
                    onClick={() => setOffset((o) => o - 1)}
                    className="flex h-8 w-8 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/40"
                  >
                    <ChevronLeft className="h-4 w-4 stroke-[1.6]" />
                  </motion.button>
                  <motion.button
                    type="button"
                    aria-label="Next period"
                    whileTap={{ scale: 0.92 }}
                    disabled={offset >= 0}
                    onClick={() => setOffset((o) => Math.min(0, o + 1))}
                    className="flex h-8 w-8 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/40 disabled:opacity-35"
                  >
                    <ChevronRight className="h-4 w-4 stroke-[1.6]" />
                  </motion.button>
                </div>
              )}
            </div>
          </div>

          {/* 3 Aligned KPI Cards */}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5">
              <div className="text-[13px] font-medium text-[var(--fg-muted)]">
                Total focus time
              </div>
              <motion.div
                key={`total-${period}-${offset}`}
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
                className="mt-2 flex flex-wrap items-center gap-2.5"
              >
                <span className="tabular-nums text-[30px] leading-none font-medium tracking-tight">
                  {formatHoursMinutes(report.totalMins)}
                </span>
                {report.deltaPct !== null && (
                  <span
                    className={cn(
                      "inline-flex h-6 items-center gap-1 rounded-md px-2 text-[12px] font-medium tabular-nums",
                      report.deltaPct >= 0
                        ? "bg-[#10b981]/12 text-[#10b981]"
                        : "bg-[#ef4444]/12 text-[#ef4444]",
                    )}
                  >
                    {report.deltaPct >= 0 ? (
                      <TrendingUp className="h-3 w-3" />
                    ) : (
                      <TrendingDown className="h-3 w-3" />
                    )}
                    {report.deltaPct >= 0 ? "+" : ""}
                    {report.deltaPct}% {deltaSuffix}
                  </span>
                )}
              </motion.div>
              <div className="mt-2 text-[12px] text-[var(--fg-muted)]">
                {report.rangeLabel}
              </div>
            </div>

            <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5">
              <div className="text-[13px] font-medium text-[var(--fg-muted)]">
                Sessions
              </div>
              <motion.div
                key={`sessions-${period}-${offset}`}
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{
                  duration: 0.22,
                  delay: 0.04,
                  ease: [0.22, 1, 0.36, 1],
                }}
                className="mt-2 tabular-nums text-[30px] leading-none font-medium tracking-tight"
              >
                {report.sessionCount.toLocaleString()}
              </motion.div>
              <div className="mt-2 text-[12px] text-[var(--fg-muted)]">
                {report.avgMins > 0
                  ? `Avg ${report.avgMins}m per session · ${sessions.length.toLocaleString()} all-time`
                  : sessions.length > 0
                    ? `No sessions in this period · ${sessions.length.toLocaleString()} all-time`
                    : "No sessions yet"}
              </div>
            </div>

            <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5">
              <div className="flex items-center justify-between text-[13px] font-medium text-[var(--fg-muted)]">
                <span>Daily goal</span>
                <span className="tabular-nums text-[var(--fg)]">
                  {dailyGoalPct}%
                </span>
              </div>
              <div className="mt-2 tabular-nums text-[30px] leading-none font-medium tracking-tight">
                {formatHoursMinutes(todayMins)}
                <span className="ml-1.5 text-[14px] font-normal text-[var(--fg-muted)]">
                  / {settings.dailyGoalHours}h
                </span>
              </div>
              <div className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-[var(--surface-elevated)]">
                <motion.div
                  initial={{ scaleX: 0 }}
                  animate={{ scaleX: dailyGoalPct / 100 }}
                  transition={{ duration: 0.48, ease: [0.22, 1, 0.36, 1] }}
                  className="h-full w-full origin-left rounded-full bg-[var(--fg)]"
                />
              </div>
            </div>
          </div>

          {/* Row 2: ReUI c-chart-7 Gradient Bar Chart + ReUI c-chart-25 Radial Category Chart */}
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
            <div className="flex flex-col rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5 lg:col-span-7">
              <div className="mb-3">
                <div className="text-[15px] font-medium">Focus activity</div>
                <p className="mt-0.5 text-[13px] text-[var(--fg-muted)]">
                  {activitySubtitle}
                </p>
              </div>

              <div className="h-52 w-full flex-1">
                {report.totalMins === 0 ? (
                  <div className="flex h-full flex-col items-center justify-center gap-2.5 text-[13px] text-[var(--fg-muted)]">
                    <span>No focus sessions in this period</span>
                    {period !== "all" && offset !== 0 && (
                      <button
                        type="button"
                        onClick={() => setOffset(0)}
                        className="h-8 rounded-lg border border-[var(--border)] bg-[var(--bg)] px-3 text-[12px] font-medium text-[var(--fg)] transition-colors hover:bg-[var(--surface-elevated)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/40"
                      >
                        Return to current period
                      </button>
                    )}
                  </div>
                ) : (
                  <ResponsiveContainer width="100%" height="100%">
                    <BarChart
                      data={report.barData}
                      margin={{ top: 10, right: 8, bottom: 4, left: 0 }}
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
                            stopOpacity={0.92}
                          />
                          <stop
                            offset="65%"
                            stopColor="var(--fg)"
                            stopOpacity={0.68}
                          />
                          <stop
                            offset="100%"
                            stopColor="var(--fg)"
                            stopOpacity={0.38}
                          />
                        </linearGradient>
                      </defs>
                      <CartesianGrid
                        vertical={false}
                        stroke="var(--border)"
                        strokeOpacity={0.45}
                      />
                      <YAxis
                        width={36}
                        tickLine={false}
                        axisLine={false}
                        tickCount={4}
                        tickFormatter={formatYAxisTick}
                        tick={{ fontSize: 11, fill: "var(--fg-muted)" }}
                      />
                      <XAxis
                        dataKey="label"
                        tickLine={false}
                        axisLine={false}
                        tickMargin={8}
                        tick={{ fontSize: 12, fill: "var(--fg-muted)" }}
                      />
                      <RechartsTooltip
                        cursor={{
                          fill: "var(--surface-elevated)",
                          opacity: 0.35,
                        }}
                        content={({ active, payload }) => {
                          if (!active || !payload?.length) return null;
                          const bucket = payload[0].payload as BarBucket;
                          return (
                            <div className="min-w-48 rounded-xl border border-[var(--border)] bg-[var(--bg)] p-3 text-[13px] shadow-md">
                              <div className="mb-2 flex items-center justify-between border-b border-[var(--border)]/70 pb-1.5">
                                <span className="font-medium text-[var(--fg)]">
                                  {bucket.tooltipTitle}
                                </span>
                                <span className="tabular-nums font-medium text-[var(--fg)]">
                                  {formatHoursMinutes(bucket.total)}
                                </span>
                              </div>
                              {bucket.breakdown.length === 0 ? (
                                <div className="text-[12px] text-[var(--fg-muted)]">
                                  No sessions
                                </div>
                              ) : (
                                <div className="space-y-1.5">
                                  {bucket.breakdown.slice(0, 5).map((item) => (
                                    <div
                                      key={item.name}
                                      className="flex items-center justify-between gap-3 text-[12px]"
                                    >
                                      <span className="flex items-center gap-2 text-[var(--fg-muted)]">
                                        <span
                                          className="h-2 w-2 shrink-0 rounded-[3px]"
                                          style={{
                                            backgroundColor: item.color,
                                          }}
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
                        key={`bar-${period}-${offset}`}
                        dataKey="total"
                        maxBarSize={36}
                        isAnimationActive={true}
                        animationDuration={420}
                        animationEasing="ease-out"
                        shape={GradientBarShape}
                        className={canDrillBar ? "cursor-pointer" : undefined}
                        onClick={(entry) => {
                          if (!canDrillBar) return;
                          const key = (entry as unknown as BarBucket)?.key;
                          if (key) drillToDate(key);
                        }}
                      />
                    </BarChart>
                  </ResponsiveContainer>
                )}
              </div>
            </div>

            {/* ReUI c-chart-25 Radial Categories Chart */}
            <div className="flex flex-col rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5 lg:col-span-5">
              <div className="mb-2">
                <div className="text-[15px] font-medium">Category share</div>
                <p className="mt-0.5 text-[13px] text-[var(--fg-muted)]">
                  Top categories by focus share
                </p>
              </div>

              {report.radialData.length === 0 ? (
                <div className="flex h-60 items-center justify-center text-[13px] text-[var(--fg-muted)]">
                  No category data in this period
                </div>
              ) : (
                <div className="flex flex-1 flex-col items-center justify-between gap-4 sm:flex-row">
                  <div className="relative h-52 w-52 shrink-0">
                    <ResponsiveContainer width="100%" height="100%">
                      <RadialBarChart
                        data={report.radialData}
                        innerRadius="42%"
                        outerRadius="98%"
                        barSize={12}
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
                                stopOpacity={0.65}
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
                            const item =
                              payload[0].payload as (typeof report.radialData)[number];
                            return (
                              <div className="min-w-44 rounded-xl border border-[var(--border)] bg-[var(--bg)] px-3.5 py-2.5 text-[13px] shadow-md">
                                <div className="flex items-center justify-between gap-3">
                                  <span className="flex items-center gap-2 text-[var(--fg-muted)]">
                                    <span
                                      className="h-2.5 w-2.5 shrink-0 rounded-[3px]"
                                      style={{ backgroundColor: item.color }}
                                    />
                                    <span>{item.name}</span>
                                  </span>
                                  <span className="tabular-nums font-medium text-[var(--fg)]">
                                    {item.pct}%
                                  </span>
                                </div>
                                <div className="mt-1 text-[12px] text-[var(--fg-muted)]">
                                  {formatHoursMinutes(item.mins)}
                                </div>
                              </div>
                            );
                          }}
                        />
                        <RadialBar
                          key={`radial-${period}-${offset}`}
                          dataKey="pct"
                          isAnimationActive={true}
                          animationDuration={480}
                          animationEasing="ease-out"
                          background={{ fill: "var(--surface-elevated)" }}
                          cornerRadius={10}
                        />
                      </RadialBarChart>
                    </ResponsiveContainer>
                    <motion.div
                      key={`radial-center-${period}-${offset}`}
                      initial={{ opacity: 0, scale: 0.92 }}
                      animate={{ opacity: 1, scale: 1 }}
                      transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
                      className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center"
                    >
                      <span className="tabular-nums text-[16px] font-semibold tracking-tight text-[var(--fg)]">
                        {formatHoursMinutes(report.totalMins)}
                      </span>
                      <span className="text-[11px] text-[var(--fg-muted)]">
                        {report.categories.length}{" "}
                        {report.categories.length === 1
                          ? "category"
                          : "categories"}
                      </span>
                    </motion.div>
                  </div>

                  <div
                    key={`cat-legend-${period}-${offset}`}
                    className="flex w-full min-w-0 flex-1 flex-col gap-2"
                  >
                    {report.categories.slice(0, 6).map((cat, idx) => (
                      <motion.div
                        key={cat.key}
                        initial={{ opacity: 0, x: 8 }}
                        animate={{ opacity: 1, x: 0 }}
                        transition={{
                          duration: 0.24,
                          delay: Math.min(idx * 0.045, 0.24),
                          ease: [0.22, 1, 0.36, 1],
                        }}
                        className="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-[13px] transition-colors hover:bg-[var(--bg)]"
                      >
                        <span className="flex min-w-0 items-center gap-2">
                          <span
                            className="h-2.5 w-2.5 shrink-0 rounded-full"
                            style={{ backgroundColor: cat.color }}
                          />
                          <span className="truncate font-medium text-[var(--fg)]">
                            {cat.name}
                          </span>
                        </span>
                        <span className="flex shrink-0 items-center gap-2 tabular-nums">
                          <span className="text-[12px] text-[var(--fg-muted)]">
                            {formatHoursMinutes(cat.mins)}
                          </span>
                          <span className="w-10 rounded-md bg-[var(--surface-elevated)] py-0.5 text-center text-[11px] font-semibold text-[var(--fg)]">
                            {cat.pct}%
                          </span>
                        </span>
                      </motion.div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </div>

          {/* Row 3: Activity Calendar (Symmetrical 4px x 4px grid, 1-click drill-down) */}
          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5">
            <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="text-[15px] font-medium">Activity calendar</div>
                <p className="mt-0.5 text-[13px] text-[var(--fg-muted)]">
                  {heatmap.activeDays} active days ·{" "}
                  {heatmap.windowSessions.toLocaleString()} sessions in the last{" "}
                  {heatmap.numWeeks === 52 ? "12 months" : "6 months"} · Click
                  any day to drill down
                </p>
              </div>

              <div className="flex items-center gap-1.5 text-[12px] text-[var(--fg-muted)]">
                <span>Less</span>
                <span className="h-3 w-3 rounded-[3px] bg-[var(--surface-elevated)]" />
                <span className="h-3 w-3 rounded-[3px] bg-[var(--fg)]/20" />
                <span className="h-3 w-3 rounded-[3px] bg-[var(--fg)]/45" />
                <span className="h-3 w-3 rounded-[3px] bg-[var(--fg)]/75" />
                <span className="h-3 w-3 rounded-[3px] bg-[var(--fg)]" />
                <span>More</span>
              </div>
            </div>

            <div className="w-full">
              <div
                className="mb-1.5 grid gap-1 pl-9 text-[11px] font-medium text-[var(--fg-muted)]"
                style={{
                  gridTemplateColumns: `repeat(${heatmap.numWeeks}, minmax(0, 1fr))`,
                }}
              >
                {heatmap.weeks.map((_, wi) => {
                  const found = heatmap.monthLabels.find(
                    (m) => m.weekIndex === wi,
                  );
                  return (
                    <div
                      key={wi}
                      className="overflow-visible whitespace-nowrap text-left"
                    >
                      {found ? found.label : ""}
                    </div>
                  );
                })}
              </div>

              <div className="flex gap-2">
                <div className="grid w-7 shrink-0 grid-rows-7 gap-1 text-[11px] text-[var(--fg-muted)]">
                  <span className="flex items-center">Mon</span>
                  <span />
                  <span className="flex items-center">Wed</span>
                  <span />
                  <span className="flex items-center">Fri</span>
                  <span />
                  <span />
                </div>

                <div
                  ref={heatmapGridRef}
                  onMouseLeave={() => setHoveredCell(null)}
                  className="relative grid flex-1 gap-1"
                  style={{
                    gridTemplateColumns: `repeat(${heatmap.numWeeks}, minmax(0, 1fr))`,
                  }}
                >
                  {heatmap.weeks.map((week, wi) => (
                    <div key={wi} className="grid grid-rows-7 gap-1">
                      {week.map((cell) => {
                        const isToday = cell.iso === todayIso;
                        return (
                          <button
                            key={cell.iso}
                            type="button"
                            disabled={cell.future}
                            onClick={() => drillToDate(cell.iso)}
                            onMouseEnter={(e) => {
                              const grid = heatmapGridRef.current;
                              if (!grid) return;
                              const gRect = grid.getBoundingClientRect();
                              const cRect =
                                e.currentTarget.getBoundingClientRect();
                              setHoveredCell({
                                iso: cell.iso,
                                mins: cell.mins,
                                count: cell.count,
                                future: cell.future,
                                x: cRect.left - gRect.left + cRect.width / 2,
                                y: cRect.top - gRect.top,
                              });
                            }}
                            onFocus={(e) => {
                              const grid = heatmapGridRef.current;
                              if (!grid) return;
                              const gRect = grid.getBoundingClientRect();
                              const cRect =
                                e.currentTarget.getBoundingClientRect();
                              setHoveredCell({
                                iso: cell.iso,
                                mins: cell.mins,
                                count: cell.count,
                                future: cell.future,
                                x: cRect.left - gRect.left + cRect.width / 2,
                                y: cRect.top - gRect.top,
                              });
                            }}
                            onBlur={() => setHoveredCell(null)}
                            className={cn(
                              "aspect-square w-full rounded-[4px] transition-colors duration-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/60",
                              !cell.future &&
                                "cursor-pointer hover:ring-1 hover:ring-[var(--fg)]/70",
                              isToday &&
                                "ring-1 ring-[var(--fg)] ring-offset-1 ring-offset-[var(--surface)]",
                              heatmapCellClass(cell.mins, cell.future),
                            )}
                          />
                        );
                      })}
                    </div>
                  ))}

                  {hoveredCell && (
                    <div
                      style={{
                        transform: `translate3d(${hoveredCell.x}px, ${hoveredCell.y - 8}px, 0) translate(-50%, -100%)`,
                      }}
                      className="pointer-events-none absolute top-0 left-0 z-50 whitespace-nowrap rounded-lg border border-[var(--border)] bg-[var(--bg)] px-3 py-2 text-[12px] text-[var(--fg)] shadow-md will-change-transform"
                    >
                      <div className="font-medium">
                        {formatFullDate(hoveredCell.iso)}
                      </div>
                      <div className="mt-0.5 text-[var(--fg-muted)]">
                        {hoveredCell.future
                          ? "Upcoming"
                          : hoveredCell.mins > 0
                            ? `${formatHoursMinutes(hoveredCell.mins)} · ${hoveredCell.count} ${hoveredCell.count === 1 ? "session" : "sessions"}`
                            : "No sessions"}
                      </div>
                    </div>
                  )}
                </div>
              </div>
            </div>
          </div>

          {/* Row 4: Recent Sessions (3-column clean 2-line rows, no nested scroll) */}
          <div className="rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-5">
            <div className="mb-3 flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <span className="text-[15px] font-medium">Recent sessions</span>
                <span className="rounded-md bg-[var(--surface-elevated)] px-1.5 py-0.5 text-[11px] font-medium tabular-nums text-[var(--fg-muted)]">
                  {recentSessions.length}
                </span>
              </div>
              {recentSessions.length > 6 && (
                <button
                  type="button"
                  onClick={() => setShowAllRecent((v) => !v)}
                  className="h-7 rounded-lg border border-[var(--border)] bg-[var(--bg)] px-2.5 text-[12px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)]"
                >
                  {showAllRecent
                    ? "Show less"
                    : `Show all (${recentSessions.length})`}
                </button>
              )}
            </div>
            {recentSessions.length === 0 ? (
              <p className="py-6 text-center text-[13px] text-[var(--fg-muted)]">
                Completed focus sessions will appear here
              </p>
            ) : (
              <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
                {(showAllRecent
                  ? recentSessions
                  : recentSessions.slice(0, 6)
                ).map((s) => {
                  const proj = s.projectId
                    ? projectMap.get(s.projectId)
                    : undefined;
                  const timeStr = TIME_FMT.format(new Date(s.completedAt));
                  return (
                    <div
                      key={s.id}
                      className="flex items-center justify-between gap-3 rounded-xl border border-[var(--border)]/60 bg-[var(--bg)]/60 px-3.5 py-2.5 transition-colors hover:bg-[var(--surface-elevated)]/60"
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        <span
                          className="h-2.5 w-2.5 shrink-0 rounded-full"
                          style={{ backgroundColor: proj?.color ?? "#737373" }}
                        />
                        <div className="min-w-0">
                          <div className="truncate text-[14px] font-medium leading-tight text-[var(--fg)]">
                            {proj?.name ?? "Focus"}
                          </div>
                          <div className="mt-0.5 text-[12px] leading-tight text-[var(--fg-muted)] tabular-nums">
                            {formatShortDate(s.dateStr)} · {timeStr}
                          </div>
                        </div>
                      </div>
                      <span className="shrink-0 tabular-nums text-[13px] font-medium text-[var(--fg-muted)]">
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
  );
});
