import { useEffect, useRef, useState } from "react";

const CLEAR_AFTER_MS = 20_000;

interface Props {
  /** What was last copied, e.g. "password". Null when nothing was copied. */
  what: string | null;
  /** From the polled status: ms until the backend clears the clipboard. */
  clearInMs: number | null;
  onDone: () => void;
}

/** "Copied" confirmation with a countdown, then "Clipboard cleared". */
export function CopyToast({ what, clearInMs, onDone }: Props) {
  const [cleared, setCleared] = useState(false);
  const wasPending = useRef(false);

  useEffect(() => {
    if (clearInMs !== null) {
      wasPending.current = true;
      setCleared(false);
    } else if (wasPending.current && what) {
      wasPending.current = false;
      setCleared(true);
      const t = window.setTimeout(() => {
        setCleared(false);
        onDone();
      }, 2500);
      return () => window.clearTimeout(t);
    }
  }, [clearInMs, what, onDone]);

  if (!what) return null;
  const pending = clearInMs !== null;
  if (!pending && !cleared) return null;
  const secs = Math.ceil((clearInMs ?? 0) / 1000);
  const pct = pending ? Math.max(0, Math.min(100, ((clearInMs ?? 0) / CLEAR_AFTER_MS) * 100)) : 0;

  return (
    <div
      role="status"
      aria-live="polite"
      className="panel fixed right-6 bottom-6 z-50 w-80 overflow-hidden"
      style={{ boxShadow: "6px 6px 0 var(--color-majorelle)" }}
    >
      <div className="flex items-center gap-3 px-4 py-3">
        <span
          aria-hidden
          className={`flex size-8 items-center justify-center border-3 border-ink text-lg font-black ${
            pending ? "bg-saffron" : "bg-paper"
          }`}
        >
          {pending ? "!" : "✓"}
        </span>
        <div className="text-sm leading-tight">
          {pending ? (
            <>
              <strong className="block text-base">Copied {what}</strong>
              <span className="text-ink-soft">
                Clipboard clears in <strong className="font-mono text-ink">{secs}s</strong>
              </span>
            </>
          ) : (
            <strong className="block text-base">Clipboard cleared</strong>
          )}
        </div>
      </div>
      <div className="h-2 border-t-3 border-ink bg-paper" aria-hidden>
        <div className="h-full bg-saffron transition-[width] duration-1000 ease-linear" style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}
