import { useEffect, useRef, type ReactNode } from "react";

interface ShredderCardProps {
  shredding: boolean;
  onShredComplete: () => void;
  stripWidth?: number;
  children: ReactNode;
}

interface Strip {
  x: number;
  w: number;
  delay: number;
  vy: number;
  rot: number;
  vrot: number;
  drift: number;
  curl: number;
}

/**
 * Wraps a task card and plays a crisp 60fps Canvas paper-shredder exit effect
 * (curling vertical strips + staggered fall + smooth collapse) when `shredding`
 * flips to true, then invokes `onShredComplete`.
 */
export function ShredderCard({
  shredding,
  onShredComplete,
  stripWidth = 12,
  children,
}: ShredderCardProps) {
  const wrapRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const doneRef = useRef(false);

  useEffect(() => {
    if (!shredding) {
      doneRef.current = false;
      return;
    }

    const wrap = wrapRef.current;
    const canvas = canvasRef.current;
    if (!wrap || !canvas) {
      onShredComplete();
      return;
    }

    const reduced = window.matchMedia(
      "(prefers-reduced-motion: reduce)",
    ).matches;
    if (reduced) {
      onShredComplete();
      return;
    }

    const rect = wrap.getBoundingClientRect();
    const W = Math.max(1, Math.round(rect.width));
    const H = Math.max(1, Math.round(rect.height));
    const fallSpace = 44;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);

    canvas.width = Math.round(W * dpr);
    canvas.height = Math.round((H + fallSpace) * dpr);
    canvas.style.width = `${W}px`;
    canvas.style.height = `${H + fallSpace}px`;

    const ctx = canvas.getContext("2d");
    if (!ctx) {
      onShredComplete();
      return;
    }

    // Read current theme surface & border colors for realistic paper strips
    const styles = getComputedStyle(document.documentElement);
    const surfaceBg =
      styles.getPropertyValue("--surface").trim() || "#161616";
    const borderCol =
      styles.getPropertyValue("--border").trim() || "#27272a";
    const fgCol = styles.getPropertyValue("--fg").trim() || "#fafafa";
    const mutedCol =
      styles.getPropertyValue("--fg-muted").trim() || "#a1a1aa";

    // Render lightweight card snapshot to offscreen canvas
    const off = document.createElement("canvas");
    off.width = Math.round(W * dpr);
    off.height = Math.round(H * dpr);
    const octx = off.getContext("2d");
    if (octx) {
      octx.scale(dpr, dpr);
      const r = 16;
      octx.beginPath();
      octx.roundRect(0.5, 0.5, W - 1, H - 1, r);
      octx.fillStyle = surfaceBg;
      octx.fill();
      octx.strokeStyle = borderCol;
      octx.lineWidth = 1;
      octx.stroke();

      // Subtle card content imprint so strips visibly carry ink as they shred
      octx.fillStyle = fgCol;
      octx.globalAlpha = 0.22;
      octx.beginPath();
      octx.roundRect(48, H * 0.3, Math.min(220, W * 0.36), 10, 4);
      octx.fill();

      octx.fillStyle = mutedCol;
      octx.globalAlpha = 0.16;
      octx.beginPath();
      octx.roundRect(48, H * 0.58, Math.min(130, W * 0.22), 7, 3);
      octx.fill();

      octx.beginPath();
      octx.roundRect(W - 110, H * 0.38, 62, 14, 5);
      octx.fill();
      octx.globalAlpha = 1;
    }

    const sw = Math.max(8, stripWidth);
    const count = Math.ceil(W / sw);
    const strips: Strip[] = [];
    for (let i = 0; i < count; i++) {
      const x = i * sw;
      const w = Math.min(sw, W - x);
      const centerDist = Math.abs(i / Math.max(1, count - 1) - 0.5);
      strips.push({
        x,
        w,
        delay: centerDist * 0.08 + Math.random() * 0.06,
        vy: 140 + Math.random() * 140,
        rot: 0,
        vrot: (Math.random() - 0.5) * 0.7,
        drift: (Math.random() - 0.5) * 28,
        curl: (Math.random() - 0.5) * 0.35,
      });
    }

    const totalDur = 0.38;
    const start = performance.now();
    let raf = 0;

    const tick = (now: number) => {
      const elapsed = (now - start) / 1000;
      ctx.save();
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, W, H + fallSpace);

      // Draw thin shredder slit glint at the top seam
      const slitAlpha = Math.max(0, 1 - elapsed / 0.26) * 0.35;
      if (slitAlpha > 0.01) {
        ctx.fillStyle = "#ef4444";
        ctx.globalAlpha = slitAlpha;
        ctx.fillRect(6, 0, W - 12, 2);
      }

      for (const st of strips) {
        const t = Math.max(0, elapsed - st.delay);
        const progress = Math.min(1, t / (totalDur - st.delay));
        const ease = progress * progress;
        const y = ease * (H * 0.55 + fallSpace) + st.vy * t * 0.12;
        const dx = st.drift * ease;
        const angle = st.vrot * ease;
        const alpha = Math.max(0, 1 - progress * 1.12);
        const scaleY = Math.max(0.25, 1 - progress * (0.45 + Math.abs(st.curl)));

        if (alpha <= 0.01) continue;

        ctx.save();
        ctx.globalAlpha = alpha;
        ctx.translate(st.x + st.w / 2 + dx, y + H / 2);
        ctx.rotate(angle);
        ctx.scale(1, scaleY);
        ctx.drawImage(
          off,
          st.x * dpr,
          0,
          st.w * dpr,
          H * dpr,
          -st.w / 2,
          -H / 2,
          st.w - 0.8,
          H,
        );
        ctx.restore();
      }

      ctx.restore();

      if (elapsed < totalDur) {
        raf = requestAnimationFrame(tick);
      } else if (!doneRef.current) {
        doneRef.current = true;
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        onShredComplete();
      }
    };

    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [shredding, stripWidth, onShredComplete]);

  return (
    <div ref={wrapRef} className="relative">
      <div className={shredding ? "pointer-events-none opacity-0" : undefined}>
        {children}
      </div>
      {shredding && (
        <canvas
          ref={canvasRef}
          aria-hidden="true"
          className="pointer-events-none absolute top-0 left-0 z-30"
        />
      )}
    </div>
  );
}
