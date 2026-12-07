import { Toast } from "@base-ui/react/toast";
import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { motion } from "motion/react";
import { cn } from "../lib/utils";

export const toastManager = Toast.createToastManager();

export interface AppToastOptions {
  description?: string;
  timeout?: number;
  actionLabel?: string;
  onAction?: () => void | Promise<void>;
}

export const appToast = {
  success(title: string, opts?: AppToastOptions) {
    const timeout = opts?.timeout ?? (opts?.onAction ? 5000 : 3200);
    const id = toastManager.add({
      title,
      description: opts?.description,
      type: "success",
      timeout,
      actionProps: opts?.onAction
        ? {
            children: opts.actionLabel ?? "Undo",
            onClick: () => {
              toastManager.close(id);
              void opts.onAction?.();
            },
          }
        : undefined,
    });
    return id;
  },
  info(title: string, opts?: AppToastOptions) {
    const timeout = opts?.timeout ?? (opts?.onAction ? 5000 : 3200);
    const id = toastManager.add({
      title,
      description: opts?.description,
      type: "info",
      timeout,
      actionProps: opts?.onAction
        ? {
            children: opts.actionLabel ?? "Undo",
            onClick: () => {
              toastManager.close(id);
              void opts.onAction?.();
            },
          }
        : undefined,
    });
    return id;
  },
  error(title: string, opts?: AppToastOptions) {
    const id = toastManager.add({
      title,
      description: opts?.description,
      type: "error",
      timeout: opts?.timeout ?? 4500,
    });
    return id;
  },
};

function ToastIcon({ type }: { type?: string }) {
  if (type === "success") {
    return (
      <CheckCircle2
        className="h-4 w-4 shrink-0 stroke-[1.9] text-[#10b981]"
        aria-hidden="true"
      />
    );
  }
  if (type === "error") {
    return (
      <AlertCircle
        className="h-4 w-4 shrink-0 stroke-[1.9] text-[#ef4444]"
        aria-hidden="true"
      />
    );
  }
  return (
    <Info
      className="h-4 w-4 shrink-0 stroke-[1.9] text-[var(--fg-muted)]"
      aria-hidden="true"
    />
  );
}

function ToastList() {
  const { toasts } = Toast.useToastManager();

  return toasts.map((toastItem) => {
    const hasAction = Boolean(toastItem.actionProps);
    const durationSec = (toastItem.timeout ?? 4000) / 1000;

    return (
      <Toast.Root
        key={toastItem.id}
        toast={toastItem}
        swipeDirection={["right", "down"]}
        className={cn(
          "group/toast pointer-events-auto absolute right-0 bottom-0 z-[calc(1000-var(--toast-index))] w-full origin-bottom overflow-hidden rounded-2xl border border-[var(--border)] bg-[var(--surface)] text-[var(--fg)] shadow-lg outline-none select-none will-change-[transform,opacity] transform-gpu",
          "[--gap:0.625rem] [--offset-y:calc(var(--toast-offset-y)*-1+calc(var(--toast-index)*var(--gap)*-1)+var(--toast-swipe-movement-y))]",
          "[transform:translateX(var(--toast-swipe-movement-x))_translateY(calc(var(--toast-swipe-movement-y)-(var(--toast-index)*min(var(--toast-index),2)*0.45rem)))_scale(calc(max(0.88,1-(var(--toast-index)*0.045))))]",
          "data-[expanded]:[transform:translateX(var(--toast-swipe-movement-x))_translateY(var(--offset-y))]",
          "transition-[transform,opacity,height] duration-250 ease-[cubic-bezier(0.22,1,0.36,1)]",
          "data-[starting-style]:[transform:translateY(120%)_scale(0.96)] data-[starting-style]:opacity-0",
          "data-[ending-style]:opacity-0 data-[ending-style]:[transform:translateY(40%)_scale(0.96)]",
          "data-[ending-style]:data-[swipe-direction=right]:[transform:translateX(calc(var(--toast-swipe-movement-x)+120%))]",
          "data-[limited]:opacity-0",
          "after:absolute after:top-full after:left-0 after:h-[calc(var(--gap)+1px)] after:w-full after:content-['']",
        )}
      >
        <Toast.Content className="flex items-center gap-3 px-4 py-3 transition-opacity duration-150 data-[behind]:opacity-0 data-[expanded]:opacity-100">
          <ToastIcon type={toastItem.type} />
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <Toast.Title className="truncate text-[13.5px] font-medium leading-snug text-[var(--fg)]" />
            {toastItem.description && (
              <Toast.Description className="truncate text-[12px] text-[var(--fg-muted)]" />
            )}
          </div>
          {hasAction && (
            <Toast.Action className="inline-flex h-7 shrink-0 cursor-pointer items-center rounded-lg bg-[var(--primary)] px-2.5 text-[12px] font-medium text-[var(--primary-fg)] transition-opacity hover:opacity-88 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--fg)]/35" />
          )}
          <Toast.Close
            aria-label="Close notification"
            className="flex h-6 w-6 shrink-0 cursor-pointer items-center justify-center rounded-md text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]"
          >
            <X className="h-3.5 w-3.5 stroke-[1.8]" />
          </Toast.Close>
        </Toast.Content>

        {hasAction && durationSec > 0 && (
          <motion.div
            initial={{ scaleX: 1 }}
            animate={{ scaleX: 0 }}
            transition={{ duration: durationSec, ease: "linear" }}
            className="h-[2px] w-full origin-left bg-[var(--fg)]/30 will-change-transform"
          />
        )}
      </Toast.Root>
    );
  });
}

export function AppToaster() {
  return (
    <Toast.Provider toastManager={toastManager} timeout={4000} limit={3}>
      <Toast.Portal>
        <Toast.Viewport className="pointer-events-none fixed right-5 bottom-5 z-50 w-[340px] max-w-[calc(100vw-2.5rem)] outline-none">
          <ToastList />
        </Toast.Viewport>
      </Toast.Portal>
    </Toast.Provider>
  );
}
