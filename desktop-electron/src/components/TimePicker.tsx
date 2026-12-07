import { useEffect, useRef, useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { Bell, ChevronDown } from "lucide-react";
import { cn } from "../lib/utils";

const HOURS = Array.from({ length: 24 }, (_, i) => i);
const MINUTES = Array.from({ length: 60 }, (_, i) => i);

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

function parseTime(value: string): { hour: number; minute: number } | null {
  const m = /^(\d{1,2}):(\d{2})$/.exec(value.trim());
  if (!m) return null;
  const h = Number(m[1]);
  const min = Number(m[2]);
  if (h < 0 || h > 23 || min < 0 || min > 59) return null;
  return { hour: h, minute: min };
}

interface TimePickerProps {
  value: string;
  onChange: (hhmm: string) => void;
  placeholder?: string;
  className?: string;
}

export function TimePicker({
  value,
  onChange,
  placeholder = "Custom",
  className,
}: TimePickerProps) {
  const [open, setOpen] = useState(false);
  const parsed = parseTime(value);
  const now = new Date();
  const activeHour = parsed?.hour ?? now.getHours();
  const activeMinute = parsed?.minute ?? now.getMinutes();

  const [hourDraft, setHourDraft] = useState(pad2(activeHour));
  const [minDraft, setMinDraft] = useState(pad2(activeMinute));

  const hourListRef = useRef<HTMLDivElement | null>(null);
  const minListRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const p = parseTime(value);
    const d = new Date();
    const h = p?.hour ?? d.getHours();
    const m = p?.minute ?? d.getMinutes();
    setHourDraft(pad2(h));
    setMinDraft(pad2(m));

    requestAnimationFrame(() => {
      const hEl = hourListRef.current?.querySelector<HTMLButtonElement>(
        `[data-hour="${h}"]`,
      );
      hEl?.scrollIntoView({ block: "center" });
      const mEl = minListRef.current?.querySelector<HTMLButtonElement>(
        `[data-min="${m}"]`,
      );
      mEl?.scrollIntoView({ block: "center" });
    });
  }, [open, value]);

  const commit = (h: number, m: number) => {
    const ch = Math.max(0, Math.min(23, h));
    const cm = Math.max(0, Math.min(59, m));
    setHourDraft(pad2(ch));
    setMinDraft(pad2(cm));
    onChange(`${pad2(ch)}:${pad2(cm)}`);
  };

  const commitDrafts = () => {
    const h = parseInt(hourDraft, 10);
    const m = parseInt(minDraft, 10);
    commit(Number.isNaN(h) ? activeHour : h, Number.isNaN(m) ? activeMinute : m);
  };

  const setNow = () => {
    const d = new Date();
    commit(d.getHours(), d.getMinutes());
    setOpen(false);
  };

  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger
        render={
          <button
            type="button"
            aria-label="Reminder time"
            className={cn(
              "flex h-10 w-[132px] shrink-0 cursor-pointer items-center justify-between rounded-xl border px-3 text-[13px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/30",
              parsed
                ? "border-[var(--fg)]/30 bg-[var(--surface)] text-[var(--fg)]"
                : "border-[var(--border)] bg-[var(--surface)] text-[var(--fg-muted)] hover:border-[var(--fg)]/25 hover:text-[var(--fg)]",
              className,
            )}
          >
            <span className="flex items-center gap-2">
              <Bell className="h-3.5 w-3.5 shrink-0 stroke-[1.75] text-[var(--fg-muted)]" />
              <span className="tabular-nums">
                {parsed ? `${pad2(parsed.hour)}:${pad2(parsed.minute)}` : placeholder}
              </span>
            </span>
            <ChevronDown
              className={cn(
                "h-3.5 w-3.5 shrink-0 text-[var(--fg-muted)] transition-transform duration-150",
                open && "rotate-180",
              )}
            />
          </button>
        }
      />

      <Popover.Portal>
        <Popover.Positioner sideOffset={6} align="start" className="z-[70]">
          <Popover.Popup className="w-[224px] origin-top-left transform-gpu rounded-2xl border border-[var(--border)] bg-[var(--bg)] p-3 text-[var(--fg)] shadow-lg outline-none will-change-[transform,opacity] [contain:layout_paint] transition-[opacity,transform] duration-100 ease-out data-[starting-style]:-translate-y-1 data-[starting-style]:opacity-0 data-[ending-style]:-translate-y-1 data-[ending-style]:opacity-0">
            {/* Direct HH : MM input */}
            <div className="mb-2.5 flex items-center justify-center gap-1.5 rounded-xl border border-[var(--border)] bg-[var(--surface)] px-2 py-1.5">
              <input
                type="text"
                inputMode="numeric"
                maxLength={2}
                aria-label="Hour"
                value={hourDraft}
                onFocus={(e) => e.currentTarget.select()}
                onChange={(e) => {
                  const digits = e.target.value.replace(/[^\d]/g, "").slice(0, 2);
                  setHourDraft(digits);
                  if (digits.length === 2) {
                    const n = parseInt(digits, 10);
                    if (!Number.isNaN(n) && n >= 0 && n <= 23) {
                      onChange(`${pad2(n)}:${pad2(activeMinute)}`);
                    }
                  }
                }}
                onBlur={commitDrafts}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    commitDrafts();
                    setOpen(false);
                  }
                }}
                className="w-10 rounded-lg bg-transparent py-0.5 text-center text-[15px] font-semibold tabular-nums text-[var(--fg)] focus:bg-[var(--surface-elevated)] focus:outline-none"
              />
              <span className="text-[14px] font-semibold text-[var(--fg-muted)] select-none">
                :
              </span>
              <input
                type="text"
                inputMode="numeric"
                maxLength={2}
                aria-label="Minute"
                value={minDraft}
                onFocus={(e) => e.currentTarget.select()}
                onChange={(e) => {
                  const digits = e.target.value.replace(/[^\d]/g, "").slice(0, 2);
                  setMinDraft(digits);
                  if (digits.length === 2) {
                    const n = parseInt(digits, 10);
                    if (!Number.isNaN(n) && n >= 0 && n <= 59) {
                      onChange(`${pad2(activeHour)}:${pad2(n)}`);
                    }
                  }
                }}
                onBlur={commitDrafts}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    commitDrafts();
                    setOpen(false);
                  }
                }}
                className="w-10 rounded-lg bg-transparent py-0.5 text-center text-[15px] font-semibold tabular-nums text-[var(--fg)] focus:bg-[var(--surface-elevated)] focus:outline-none"
              />
            </div>

            {/* Column labels */}
            <div className="mb-1 grid grid-cols-2 gap-2 px-1 text-center text-[11px] font-medium text-[var(--fg-muted)]">
              <span>Hour</span>
              <span>Min</span>
            </div>

            {/* Dual Scroll Columns */}
            <div className="grid grid-cols-2 gap-2">
              <div
                ref={hourListRef}
                className="no-scrollbar h-[176px] space-y-0.5 overflow-y-auto rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1"
              >
                {HOURS.map((h) => {
                  const isSel = parsed ? parsed.hour === h : activeHour === h;
                  return (
                    <button
                      key={h}
                      type="button"
                      data-hour={h}
                      onClick={() => commit(h, activeMinute)}
                      className={cn(
                        "flex h-8 w-full cursor-pointer items-center justify-center rounded-lg text-[13px] font-medium tabular-nums transition-colors",
                        isSel
                          ? "bg-[var(--primary)] text-[var(--primary-fg)]"
                          : "text-[var(--fg-muted)] hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]",
                      )}
                    >
                      {pad2(h)}
                    </button>
                  );
                })}
              </div>

              <div
                ref={minListRef}
                className="no-scrollbar h-[176px] space-y-0.5 overflow-y-auto rounded-xl border border-[var(--border)] bg-[var(--surface)] p-1"
              >
                {MINUTES.map((m) => {
                  const isSel = parsed ? parsed.minute === m : activeMinute === m;
                  return (
                    <button
                      key={m}
                      type="button"
                      data-min={m}
                      onClick={() => commit(activeHour, m)}
                      className={cn(
                        "flex h-8 w-full cursor-pointer items-center justify-center rounded-lg text-[13px] font-medium tabular-nums transition-colors",
                        isSel
                          ? "bg-[var(--primary)] text-[var(--primary-fg)]"
                          : "text-[var(--fg-muted)] hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]",
                      )}
                    >
                      {pad2(m)}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Footer */}
            <div className="mt-2.5 flex items-center justify-between gap-2 border-t border-[var(--border)] pt-2.5">
              <button
                type="button"
                onClick={setNow}
                className="h-7 cursor-pointer rounded-lg border border-[var(--border)] bg-[var(--surface)] px-2.5 text-[12px] font-medium text-[var(--fg-muted)] transition-colors hover:text-[var(--fg)]"
              >
                Now
              </button>
              <button
                type="button"
                onClick={() => {
                  commitDrafts();
                  setOpen(false);
                }}
                className="h-7 cursor-pointer rounded-lg bg-[var(--primary)] px-3 text-[12px] font-medium text-[var(--primary-fg)] transition-opacity hover:opacity-90"
              >
                Done
              </button>
            </div>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
