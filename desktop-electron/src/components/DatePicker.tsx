import { useMemo, useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { Calendar, ChevronDown, ChevronLeft, ChevronRight } from "lucide-react";
import { cn } from "../lib/utils";
import { getTodayIso } from "../types";

const WEEKDAYS = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
const DISPLAY_FMT = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
  year: "numeric",
});
const MONTH_YEAR_FMT = new Intl.DateTimeFormat("en-US", {
  month: "long",
  year: "numeric",
});

function parseIso(iso: string): Date | null {
  const [y, m, d] = iso.split("-").map(Number);
  if (!y || !m || !d) return null;
  return new Date(y, m - 1, d);
}

function toIso(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function addDays(base: Date, delta: number): Date {
  const next = new Date(base.getFullYear(), base.getMonth(), base.getDate());
  next.setDate(next.getDate() + delta);
  return next;
}

interface DatePickerProps {
  value: string;
  onChange: (iso: string) => void;
  placeholder?: string;
  className?: string;
}

export function DatePicker({
  value,
  onChange,
  placeholder = "Pick a date",
  className,
}: DatePickerProps) {
  const [open, setOpen] = useState(false);
  const todayIso = getTodayIso();
  const selectedDate = useMemo(() => parseIso(value), [value]);

  const [viewMonth, setViewMonth] = useState(() => {
    const initial = selectedDate ?? new Date();
    return new Date(initial.getFullYear(), initial.getMonth(), 1);
  });

  const handleOpenChange = (nextOpen: boolean) => {
    setOpen(nextOpen);
    if (nextOpen) {
      const base = parseIso(value) ?? new Date();
      setViewMonth(new Date(base.getFullYear(), base.getMonth(), 1));
    }
  };

  const days = useMemo(() => {
    const year = viewMonth.getFullYear();
    const month = viewMonth.getMonth();
    const firstOfMonth = new Date(year, month, 1);
    const startOffset = firstOfMonth.getDay();
    const gridStart = new Date(year, month, 1 - startOffset);

    const cells: { iso: string; day: number; inMonth: boolean }[] = [];
    for (let i = 0; i < 42; i++) {
      const d = new Date(
        gridStart.getFullYear(),
        gridStart.getMonth(),
        gridStart.getDate() + i,
      );
      cells.push({
        iso: toIso(d),
        day: d.getDate(),
        inMonth: d.getMonth() === month,
      });
    }
    return cells;
  }, [viewMonth]);

  const selectDate = (iso: string) => {
    onChange(iso);
    setOpen(false);
  };

  const displayLabel = selectedDate
    ? DISPLAY_FMT.format(selectedDate)
    : placeholder;

  return (
    <Popover.Root open={open} onOpenChange={handleOpenChange}>
      <Popover.Trigger
        render={
          <button
            type="button"
            className={cn(
              "mt-2 flex h-10 w-full cursor-pointer items-center justify-between rounded-xl border border-[var(--border)] bg-[var(--surface)] px-3.5 text-[14px] transition-colors hover:border-[var(--fg)]/25 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/30",
              selectedDate ? "text-[var(--fg)]" : "text-[var(--fg-muted)]",
              className,
            )}
          >
            <span className="flex items-center gap-2.5">
              <Calendar className="h-4 w-4 shrink-0 stroke-[1.7] text-[var(--fg-muted)]" />
              <span className="tabular-nums font-medium">{displayLabel}</span>
            </span>
            <ChevronDown
              className={cn(
                "h-4 w-4 shrink-0 text-[var(--fg-muted)] transition-transform duration-150",
                open && "rotate-180",
              )}
            />
          </button>
        }
      />

      <Popover.Portal>
        <Popover.Positioner sideOffset={6} align="start" className="z-[70]">
          <Popover.Popup className="w-[288px] origin-top-left transform-gpu rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-3 text-[var(--fg)] shadow-lg outline-none will-change-[transform,opacity] [contain:layout_paint] transition-[opacity,transform] duration-100 ease-out data-[starting-style]:-translate-y-1 data-[starting-style]:opacity-0 data-[ending-style]:-translate-y-1 data-[ending-style]:opacity-0">
            {/* Month Header */}
            <div className="mb-2.5 flex items-center justify-between px-0.5">
              <button
                type="button"
                aria-label="Previous month"
                onClick={() =>
                  setViewMonth(
                    (m) => new Date(m.getFullYear(), m.getMonth() - 1, 1),
                  )
                }
                className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)]"
              >
                <ChevronLeft className="h-4 w-4 stroke-[1.8]" />
              </button>

              <span className="text-[13px] font-semibold tracking-tight text-[var(--fg)]">
                {MONTH_YEAR_FMT.format(viewMonth)}
              </span>

              <button
                type="button"
                aria-label="Next month"
                onClick={() =>
                  setViewMonth(
                    (m) => new Date(m.getFullYear(), m.getMonth() + 1, 1),
                  )
                }
                className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)]"
              >
                <ChevronRight className="h-4 w-4 stroke-[1.8]" />
              </button>
            </div>

            {/* Weekday Labels */}
            <div className="mb-1 grid grid-cols-7 text-center text-[11px] font-medium text-[var(--fg-muted)]">
              {WEEKDAYS.map((w) => (
                <div key={w} className="py-1">
                  {w}
                </div>
              ))}
            </div>

            {/* 6x7 Day Grid */}
            <div className="grid grid-cols-7 gap-0.5">
              {days.map((cell) => {
                const isSelected = cell.iso === value;
                const isToday = cell.iso === todayIso;
                return (
                  <button
                    key={cell.iso}
                    type="button"
                    onClick={() => selectDate(cell.iso)}
                    className={cn(
                      "flex h-8 w-full cursor-pointer items-center justify-center rounded-lg text-[12.5px] tabular-nums transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35",
                      isSelected
                        ? "bg-[var(--primary)] font-semibold text-[var(--primary-fg)]"
                        : isToday
                          ? "bg-[var(--surface-elevated)] font-semibold text-[var(--fg)] hover:bg-[var(--primary)] hover:text-[var(--primary-fg)]"
                          : cell.inMonth
                            ? "text-[var(--fg)] hover:bg-[var(--surface)]"
                            : "text-[var(--fg-muted)]/40 hover:bg-[var(--surface)] hover:text-[var(--fg-muted)]",
                    )}
                  >
                    {cell.day}
                  </button>
                );
              })}
            </div>

            {/* Quick Presets */}
            <div className="mt-2.5 flex items-center gap-1.5 border-t border-[var(--border)] pt-2.5">
              {[
                { label: "Today", delta: 0 },
                { label: "Tomorrow", delta: 1 },
                { label: "Next week", delta: 7 },
              ].map((preset) => {
                const targetIso = toIso(addDays(new Date(), preset.delta));
                const active = value === targetIso;
                return (
                  <button
                    key={preset.label}
                    type="button"
                    onClick={() => selectDate(targetIso)}
                    className={cn(
                      "h-7 flex-1 cursor-pointer rounded-lg border text-[11.5px] font-medium transition-colors",
                      active
                        ? "border-[var(--primary)] bg-[var(--primary)] text-[var(--primary-fg)]"
                        : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:text-[var(--fg)]",
                    )}
                  >
                    {preset.label}
                  </button>
                );
              })}
            </div>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
