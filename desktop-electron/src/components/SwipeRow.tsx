import React, {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import {
  animate,
  motion,
  useMotionValue,
  useReducedMotion,
  useTransform,
} from "motion/react";
import { Trash2 } from "lucide-react";

const HYST = 10;
const FLICK = 110;
const DECEL = 0.998;
const VMAX = 1500;
const EASE_OUT: [number, number, number, number] = [0.23, 1, 0.32, 1];
const SPRING_UI = { type: "spring" as const, duration: 0.28, bounce: 0 };

export interface SwipeAction {
  id: string;
  label: string;
  icon?: ReactNode;
  color?: string;
  dismiss?: boolean;
  onSelect?: () => void;
}

export interface SwipeRowProps {
  children?: ReactNode;
  actions?: SwipeAction[];
  actionWidth?: number;
  direction?: "left" | "right";
  snapBounce?: number;
  resistance?: number;
  commitAt?: number;
  fullSwipe?: boolean;
  disabled?: boolean;
  onAction?: (action: SwipeAction) => void;
  onCommit?: (action: SwipeAction) => void;
  className?: string;
  style?: CSSProperties;
}

type Sample = [number, number];

interface Grip {
  id: number;
  x0: number;
  y0: number;
  grab: number | null;
  moved: boolean;
  hist: Sample[];
}

interface Live {
  move: (e: PointerEvent) => void;
  up: (e: PointerEvent) => void;
}

const clamp = (v: number, lo: number, hi: number) =>
  Math.min(hi, Math.max(lo, v));
const rubber = (o: number, dim: number, c: number) =>
  (o * dim * c) / (dim + c * Math.abs(o));
const unrubber = (y: number, dim: number, c: number) =>
  (y * dim) / (c * Math.max(1, dim - Math.abs(y)));
const project = (v: number) => ((v / 1000) * DECEL) / (1 - DECEL);
const velocityOf = (hist: Sample[]) => {
  if (hist.length < 2) return 0;
  const a = hist[0];
  const b = hist[hist.length - 1];
  return ((b[1] - a[1]) / Math.max(1, b[0] - a[0])) * 1000;
};

const watchWindow = (live: { current: Live }) => {
  const onMove = (e: PointerEvent) => {
    if (e.isTrusted) live.current.move(e);
  };
  const onUp = (e: PointerEvent) => {
    if (e.isTrusted) live.current.up(e);
  };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
  window.addEventListener("pointercancel", onUp);
  return () => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onUp);
  };
};

export const SwipeRow: React.FC<SwipeRowProps> = ({
  children,
  actions = [],
  actionWidth = 72,
  direction = "left",
  snapBounce = 0.16,
  resistance = 0.55,
  commitAt = 0.52,
  fullSwipe = true,
  disabled = false,
  onAction,
  onCommit,
  className = "",
  style,
}) => {
  const reduce = useReducedMotion();
  const s = direction === "left" ? -1 : 1;
  const A = actionWidth;
  const n = actions.length;
  const D = n * A;
  const c = clamp(resistance, 0.05, 1);
  const primary = actions[0];
  const [open, setOpen] = useState(false);

  const root = useRef<HTMLDivElement>(null);
  const w = useRef(420);
  const grip = useRef<Grip | null>(null);
  const unwatch = useRef<(() => void) | null>(null);
  const live = useRef<Live>({} as Live);

  const x = useMotionValue(0);
  const spread = useMotionValue(0);
  const commitPoint = () => Math.max(commitAt * w.current, D + A / 2);
  const canCommit = () => fullSwipe && n > 0 && commitPoint() <= w.current;
  const exposed = useTransform(x, (v) => s * v);
  const surfaceXf = useTransform(x, (v) =>
    Math.abs(v) < 0.25 ? "none" : `translate3d(${Math.round(v)}px, 0, 0)`,
  );
  const railOpacity = useTransform(exposed, (e: number) =>
    e > 2 ? Math.min(1, e / 24) : 0,
  );
  const shift = useTransform(
    [exposed, spread],
    ([e, p]: number[]) => p * Math.max(0, e - A),
  );
  const blockXf = useTransform(shift, (v) =>
    Math.abs(v) < 0.25 ? "none" : `translate3d(${Math.round(s * v)}px, 0, 0)`,
  );

  const map = (raw: number) => {
    const W = w.current;
    if (raw < 0) return rubber(raw, W, c);
    if (raw <= D) return raw;
    if (!canCommit()) return D + rubber(raw - D, W, c);
    const C = commitPoint();
    const knee = D + (C - D) / c;
    return raw <= knee ? D + c * (raw - D) : C + rubber(raw - knee, W, c);
  };

  const inv = (ex: number) => {
    const W = w.current;
    if (ex < 0) return unrubber(ex, W, c);
    if (ex <= D) return ex;
    if (!canCommit()) return D + unrubber(ex - D, W, c);
    const C = commitPoint();
    const knee = D + (C - D) / c;
    return ex <= C ? D + (ex - D) / c : knee + unrubber(ex - C, W, c);
  };

  useLayoutEffect(() => {
    const el = root.current;
    if (!el) return undefined;
    w.current = el.offsetWidth || w.current;
    const observer = new ResizeObserver((entries) => {
      const width = entries[0]?.contentRect.width;
      if (width) w.current = width;
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(
    () => () => {
      unwatch.current?.();
    },
    [],
  );

  const settle = (target: number, v = 0) => {
    if (reduce) {
      animate(x, s * target, {
        duration: 0.16,
        ease: EASE_OUT,
        onComplete: () => {
          if (target === 0) x.set(0);
        },
      });
      return;
    }
    const flick = Math.abs(v) >= FLICK;
    animate(
      x,
      s * target,
      flick
        ? {
            type: "spring",
            duration: 0.36,
            bounce: snapBounce,
            velocity: s * clamp(v, -VMAX, VMAX),
            onComplete: () => {
              if (target === 0) x.set(0);
            },
          }
        : {
            ...SPRING_UI,
            velocity: s * v,
            onComplete: () => {
              if (target === 0) x.set(0);
            },
          },
    );
  };

  const setSpread = (on: boolean) => {
    if ((spread.get() === 1) === on) return;
    if (reduce) spread.set(on ? 1 : 0);
    else animate(spread, on ? 1 : 0, SPRING_UI);
  };

  const closeRow = () => {
    setOpen(false);
    setSpread(false);
    settle(0);
  };

  const runAction = (action: SwipeAction) => {
    setOpen(false);
    setSpread(false);
    if (action.dismiss) {
      x.stop();
      x.set(0);
      onCommit?.(action);
      action.onSelect?.();
      return;
    }
    settle(0);
    onAction?.(action);
    action.onSelect?.();
  };

  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (disabled || n === 0 || e.button !== 0) return;
    // Never hijack clicks on interactive controls inside the task card
    const target = e.target as HTMLElement | null;
    if (target?.closest("button, input, a, textarea, select")) return;

    x.stop();
    const cur = s * x.get();
    grip.current = {
      id: e.pointerId,
      x0: e.clientX,
      y0: e.clientY,
      grab: null,
      moved: false,
      hist: [[e.timeStamp, cur]],
    };
    unwatch.current?.();
    unwatch.current = watchWindow(live);
  };

  live.current = {
    move: (e: PointerEvent) => {
      const g = grip.current;
      if (!g || e.pointerId !== g.id) return;
      const dx = e.clientX - g.x0;
      const dy = e.clientY - g.y0;
      if (g.grab === null) {
        if (Math.hypot(dx, dy) < HYST) return;
        if (Math.abs(dy) > Math.abs(dx) * 0.9) {
          grip.current = null;
          unwatch.current?.();
          unwatch.current = null;
          return;
        }
        g.grab = inv(s * x.get()) - s * dx;
        g.moved = true;
      }
      const ex = map(g.grab + s * dx);
      x.set(s * ex);
      const t = e.timeStamp;
      g.hist.push([t, ex]);
      while (g.hist.length > 2 && t - g.hist[0][0] > 90) g.hist.shift();
      if (canCommit()) setSpread(ex >= commitPoint());
    },
    up: (e: PointerEvent) => {
      const g = grip.current;
      if (!g || e.pointerId !== g.id) return;
      grip.current = null;
      unwatch.current?.();
      unwatch.current = null;
      if (!g.moved) {
        if (open) closeRow();
        return;
      }
      const ex = s * x.get();
      const v = velocityOf(g.hist);
      if (canCommit() && primary && ex >= commitPoint()) {
        runAction(primary);
        return;
      }
      setSpread(false);
      const projected = ex + project(v);
      const nextOpen = projected >= D * 0.45;
      setOpen(nextOpen);
      settle(nextOpen ? D : 0, v);
    },
  };

  return (
    <div
      ref={root}
      className={`relative overflow-hidden rounded-2xl ${className}`}
      style={style}
    >
      {/* Revealed Action Drawer */}
      {n > 0 && !disabled && (
        <motion.div
          style={{ opacity: railOpacity }}
          className="absolute inset-0 flex items-stretch justify-end bg-[var(--surface-elevated)]"
        >
          {[...actions].reverse().map((action) => {
            const isPrimary = action === primary;
            return (
              <motion.button
                key={action.id}
                type="button"
                onClick={() => runAction(action)}
                style={{
                  width: A,
                  backgroundColor: action.color ?? "#ef4444",
                  transform: isPrimary ? blockXf : undefined,
                }}
                className="flex shrink-0 cursor-pointer flex-col items-center justify-center gap-1 text-[11px] font-medium text-white select-none focus-visible:outline-none"
              >
                {action.icon ?? <Trash2 className="h-4 w-4 stroke-[1.8]" />}
                <span>{action.label}</span>
              </motion.button>
            );
          })}
        </motion.div>
      )}

      {/* Draggable Foreground Task Surface */}
      <motion.div
        onPointerDown={onPointerDown}
        style={{ transform: surfaceXf, touchAction: "pan-y" }}
        className="relative z-10"
      >
        {children}
      </motion.div>
    </div>
  );
};
