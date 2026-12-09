import { useEffect, useRef, useState } from "react";
import { api, type Status } from "../api";

const POLL_MS = 1000;
const ACTIVITY_EVENTS = ["keydown", "pointerdown", "pointermove", "wheel"] as const;

/**
 * Polls the backend status once a second. Reports `touch: true` only if the
 * user interacted with the window since the last poll, so an idle open window
 * still auto-locks. The lock decision itself is made in Rust.
 */
export function useStatus() {
  const [status, setStatus] = useState<Status | null>(null);
  const active = useRef(false);

  useEffect(() => {
    const mark = () => {
      active.current = true;
    };
    ACTIVITY_EVENTS.forEach((e) => window.addEventListener(e, mark, { passive: true }));

    let cancelled = false;
    const tick = async () => {
      const touch = active.current;
      active.current = false;
      try {
        const s = await api.status(touch);
        if (!cancelled) setStatus(s);
      } catch {
        /* status never fails in practice; keep the last value */
      }
    };
    tick();
    const id = window.setInterval(tick, POLL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(id);
      ACTIVITY_EVENTS.forEach((e) => window.removeEventListener(e, mark));
    };
  }, []);

  return [status, setStatus] as const;
}
