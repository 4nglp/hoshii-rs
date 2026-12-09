import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Entry, type EntrySummary, type Status } from "../api";
import { CopyToast } from "../components/CopyToast";
import { EntryForm } from "../components/EntryForm";
import { EntryList } from "../components/EntryList";
import { EntryView } from "../components/EntryView";
import { Generator } from "../components/Generator";
import { Wordmark } from "../components/Wordmark";
import { errorCode, errorMessage } from "../lib/errors";

type Pane =
  | { kind: "none" }
  | { kind: "view"; id: string }
  | { kind: "new" }
  | { kind: "edit"; entry: Entry }
  | { kind: "generator" };

interface Props {
  status: Status;
  setStatus: (s: Status) => void;
  onLock: () => void;
}

function mmss(sec: number) {
  return `${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, "0")}`;
}

export function Vault({ status, setStatus, onLock }: Props) {
  const [entries, setEntries] = useState<EntrySummary[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [query, setQuery] = useState("");
  const [pane, setPane] = useState<Pane>({ kind: "none" });
  const [listError, setListError] = useState<string | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const seq = useRef(0);

  // Instant search: every keystroke queries the backend; stale replies are dropped.
  const refresh = useCallback(async (q: string) => {
    const n = ++seq.current;
    try {
      const r = await api.search(q);
      if (n === seq.current) {
        setEntries(r);
        setLoaded(true);
        setListError(null);
      }
    } catch (e) {
      if (errorCode(e) !== "locked") setListError(errorMessage(e));
    }
  }, []);

  useEffect(() => {
    refresh(query);
  }, [query, refresh]);

  useEffect(() => searchRef.current?.focus(), []);

  const onCopied = useCallback(
    (what: string) => {
      setCopied(what);
      api.status(true).then(setStatus).catch(() => {});
    },
    [setStatus],
  );
  const clearCopied = useCallback(() => setCopied(null), []);

  const backToList = useCallback(() => {
    setPane((p) => (p.kind === "edit" ? { kind: "view", id: p.entry.id } : { kind: "none" }));
  }, []);

  // Global shortcuts.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement).closest("input, textarea");
      if (e.ctrlKey && !e.altKey && !e.shiftKey) {
        const k = e.key.toLowerCase();
        if (k === "f" || k === "k") {
          e.preventDefault();
          searchRef.current?.focus();
          searchRef.current?.select();
        } else if (k === "n") {
          e.preventDefault();
          setPane({ kind: "new" });
        } else if (k === "g") {
          e.preventDefault();
          setPane({ kind: "generator" });
        } else if (k === "l") {
          e.preventDefault();
          onLock();
        }
      } else if (e.key === "/" && !typing) {
        e.preventDefault();
        searchRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onLock]);

  const selectedId = pane.kind === "view" ? pane.id : pane.kind === "edit" ? pane.entry.id : null;
  const lockIn = status.lockInSeconds ?? 0;

  return (
    <div className="flex h-full flex-col">
      {/* ---------------------------------------------------------- header */}
      <header className="flex items-center gap-4 border-b-3 border-ink bg-paper-hi px-5 py-3">
        <Wordmark size="sm" />
        <span className="hidden border-l-3 border-ink pl-4 text-xs font-bold tracking-[0.3em] text-ink-soft sm:inline">
          HOSHII
        </span>
        <div className="ml-auto flex items-center gap-3">
          <span
            className={`text-sm ${lockIn <= 30 ? "font-bold text-danger" : "text-ink-soft"}`}
            title="Auto-lock after inactivity"
            aria-live={lockIn <= 30 ? "polite" : "off"}
          >
            Locks in <span className="font-mono">{mmss(lockIn)}</span>
          </span>
          <button
            type="button"
            className={`btn btn-sm ${pane.kind === "generator" ? "bg-saffron!" : ""}`}
            aria-pressed={pane.kind === "generator"}
            onClick={() => setPane(pane.kind === "generator" ? { kind: "none" } : { kind: "generator" })}
          >
            Generator <span className="kbd">Ctrl G</span>
          </button>
          <button type="button" className="btn btn-sm bg-ink! text-paper!" onClick={onLock}>
            Lock <span className="kbd">Ctrl L</span>
          </button>
        </div>
      </header>

      <div className="flex min-h-0 flex-1">
        {/* -------------------------------------------------------- sidebar */}
        <nav className="flex w-80 shrink-0 flex-col border-r-3 border-ink bg-paper" aria-label="Vault entries">
          <div className="flex flex-col gap-3 border-b-3 border-ink p-4">
            <div className="relative">
              <label htmlFor="search" className="sr-only">
                Search titles
              </label>
              <input
                ref={searchRef}
                id="search"
                type="search"
                className="input pr-14"
                placeholder="Search titles…"
                value={query}
                autoComplete="off"
                spellCheck={false}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "ArrowDown" || e.key === "Enter") {
                    const first = document.querySelector<HTMLButtonElement>("[data-entry]");
                    if (first) {
                      e.preventDefault();
                      first.focus();
                      setPane({ kind: "view", id: first.dataset.entry! });
                    }
                  } else if (e.key === "Escape" && query) {
                    e.preventDefault();
                    setQuery("");
                  }
                }}
              />
              <span className="kbd pointer-events-none absolute top-1/2 right-3 -translate-y-1/2" aria-hidden>
                Ctrl F
              </span>
            </div>
            <button type="button" className="btn btn-primary w-full" onClick={() => setPane({ kind: "new" })}>
              + New entry <span className="kbd border-white! bg-majorelle-dk! text-white!">Ctrl N</span>
            </button>
          </div>

          <div className="min-h-0 flex-1 overflow-y-auto">
            {listError ? (
              <p role="alert" className="p-4 text-sm font-semibold text-danger">
                {listError}
              </p>
            ) : (
              loaded && (
                <EntryList
                  entries={entries}
                  selectedId={selectedId}
                  query={query}
                  onSelect={(id) => setPane({ kind: "view", id })}
                />
              )
            )}
          </div>
          <p className="border-t-3 border-ink px-4 py-2 text-xs text-ink-soft">
            {entries.length} {entries.length === 1 ? "entry" : "entries"}
            {query && " matching"} · <span className="kbd">↑</span> <span className="kbd">↓</span> to browse
          </p>
        </nav>

        {/* ---------------------------------------------------------- pane */}
        {/* Bottom padding keeps content clear of the copy toast. */}
        <main className="min-w-0 flex-1 overflow-y-auto p-8 pb-32">
          <div className="mx-auto max-w-2xl">
            {pane.kind === "view" && (
              <EntryView
                key={pane.id}
                id={pane.id}
                onEdit={(entry) => setPane({ kind: "edit", entry })}
                onDeleted={() => {
                  setPane({ kind: "none" });
                  refresh(query);
                  searchRef.current?.focus();
                }}
                onCopied={onCopied}
              />
            )}
            {(pane.kind === "new" || pane.kind === "edit") && (
              <EntryForm
                key={pane.kind === "edit" ? pane.entry.id : "new"}
                initial={pane.kind === "edit" ? pane.entry : undefined}
                onSaved={(s) => {
                  setPane({ kind: "view", id: s.id });
                  if (query && !s.title.toLowerCase().includes(query.trim().toLowerCase())) setQuery("");
                  else refresh(query);
                }}
                onCancel={backToList}
              />
            )}
            {pane.kind === "generator" && (
              <Generator onCopied={onCopied} onClose={() => setPane({ kind: "none" })} />
            )}
            {pane.kind === "none" && <EmptyPane hasEntries={entries.length > 0 || !!query} />}
          </div>
        </main>
      </div>

      <CopyToast what={copied} clearInMs={status.clipboardClearInMs} onDone={clearCopied} />
    </div>
  );
}

function EmptyPane({ hasEntries }: { hasEntries: boolean }) {
  const shortcuts: [string, string][] = [
    ["Ctrl F", "Search"],
    ["Ctrl N", "New entry"],
    ["Ctrl G", "Generator"],
    ["Ctrl L", "Lock now"],
    ["Ctrl E", "Edit open entry"],
    ["Ctrl Shift C", "Copy password"],
    ["Ctrl Shift U", "Copy username"],
    ["Esc", "Cancel / close"],
  ];
  return (
    <section className="panel screentone relative mt-6 p-8" aria-labelledby="empty-title">
      <div className="bg-paper-hi p-6 shadow-[0_0_0_3px_var(--color-ink)]">
        <h2 id="empty-title" className="text-2xl font-extrabold">
          {hasEntries ? "Pick an entry" : "Your vault is empty"}
        </h2>
        <p className="mt-1 text-ink-soft">
          {hasEntries
            ? "Choose a login on the left, or search for one."
            : "Add your first login with New entry. Everything except the title is encrypted."}
        </p>
        <dl className="mt-6 grid grid-cols-2 gap-x-6 gap-y-2 text-sm">
          {shortcuts.map(([k, v]) => (
            <div key={k} className="flex items-center justify-between gap-3 border-b-2 border-dotted border-ink/30 pb-1">
              <dt className="text-ink-soft">{v}</dt>
              <dd>
                <span className="kbd">{k}</span>
              </dd>
            </div>
          ))}
        </dl>
      </div>
    </section>
  );
}
