import { estimateStrength } from "../lib/strength";

const FILL = ["bg-danger", "bg-danger", "bg-saffron", "bg-majorelle", "bg-majorelle"];

export function StrengthMeter({ password, id }: { password: string; id: string }) {
  const s = estimateStrength(password);
  return (
    <div id={id} aria-live="polite">
      <div className="flex gap-1" aria-hidden>
        {[0, 1, 2, 3, 4].map((i) => (
          <div
            key={i}
            className={`h-2.5 flex-1 border-2 border-ink ${password && i <= s.score ? FILL[s.score] : "bg-paper-hi"}`}
          />
        ))}
      </div>
      <p className="mt-1.5 text-sm text-ink-soft">
        {s.label && <strong className="font-bold text-ink">{s.label}. </strong>}
        {s.hint}
      </p>
    </div>
  );
}
