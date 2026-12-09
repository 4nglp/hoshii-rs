import { forwardRef, type KeyboardEvent } from "react";
import type { EntrySummary } from "../api";

interface Props {
  entries: EntrySummary[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  query: string;
}

function relative(ms: number): string {
  const s = Math.round((Date.now() - ms) / 1000);
  if (s < 60) return "just now";
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60);
  if (h < 24) return `${h} h ago`;
  const d = Math.round(h / 24);
  if (d < 30) return `${d} d ago`;
  return new Date(ms).toLocaleDateString();
}

/**
 * Keyboard: ↑/↓ move between entries and open them, Home/End jump,
 * Enter/Space open the focused entry.
 */
export const EntryList = forwardRef<HTMLUListElement, Props>(function EntryList(
  { entries, selectedId, onSelect, query },
  ref,
) {
  function onKeyDown(e: KeyboardEvent<HTMLUListElement>) {
    const items = Array.from(e.currentTarget.querySelectorAll<HTMLButtonElement>("[data-entry]"));
    const i = items.indexOf(document.activeElement as HTMLButtonElement);
    let next = -1;
    if (e.key === "ArrowDown") next = Math.min(i + 1, items.length - 1);
    else if (e.key === "ArrowUp") next = i <= 0 ? -1 : i - 1;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = items.length - 1;
    else return;
    e.preventDefault();
    if (e.key === "ArrowUp" && i <= 0) {
      document.getElementById("search")?.focus();
      return;
    }
    items[next]?.focus();
    const id = items[next]?.dataset.entry;
    if (id) onSelect(id);
  }

  if (entries.length === 0) {
    return (
      <p className="px-4 py-6 text-sm text-ink-soft">
        {query ? (
          <>
            No titles match <strong className="text-ink">“{query}”</strong>.
          </>
        ) : (
          "No entries yet."
        )}
      </p>
    );
  }

  return (
    <ul ref={ref} className="flex flex-col" aria-label="Entries" onKeyDown={onKeyDown}>
      {entries.map((e) => {
        const selected = e.id === selectedId;
        return (
          <li key={e.id}>
            <button
              type="button"
              data-entry={e.id}
              aria-current={selected ? "true" : undefined}
              onClick={() => onSelect(e.id)}
              className={`group flex w-full items-center gap-3 border-b-3 border-ink px-4 py-3 text-left outline-offset-[-6px]! ${
                selected ? "on-majorelle bg-majorelle text-white" : "hover:bg-white"
              }`}
            >
              <span
                aria-hidden
                className={`flex size-9 shrink-0 items-center justify-center border-3 text-lg font-extrabold ${
                  selected ? "border-white bg-white text-majorelle" : "border-ink bg-paper text-ink"
                }`}
              >
                {e.title.trim().charAt(0).toUpperCase() || "?"}
              </span>
              <span className="min-w-0">
                <span className="block truncate font-bold">{e.title}</span>
                <span className={`block text-xs ${selected ? "text-white/80" : "text-ink-soft"}`}>
                  Updated {relative(e.updatedAt)}
                </span>
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
});
