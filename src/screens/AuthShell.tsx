import type { ReactNode } from "react";
import { Wordmark } from "../components/Wordmark";

/** Full-window screentone backdrop with speed lines and a centred panel. */
export function AuthShell({ children, tagline }: { children: ReactNode; tagline: string }) {
  return (
    <div className="screentone relative flex min-h-full items-center justify-center overflow-hidden p-6">
      <div className="speedlines pointer-events-none absolute inset-0" aria-hidden />
      <div className="screentone-fade pointer-events-none absolute inset-0" aria-hidden />
      <main className="relative flex w-full max-w-md flex-col items-center">
        <Wordmark />
        <p className="mt-4 mb-7 text-center text-sm font-semibold text-ink-soft">{tagline}</p>
        <div className="panel w-full p-7">{children}</div>
      </main>
    </div>
  );
}
