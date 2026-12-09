import { useEffect, useRef, useState } from "react";
import { api, type Entry, type SecretField } from "../api";
import { errorMessage } from "../lib/errors";

interface Props {
  id: string;
  onEdit: (entry: Entry) => void;
  onDeleted: () => void;
  onCopied: (what: string) => void;
}

export function EntryView({ id, onEdit, onDeleted, onCopied }: Props) {
  const [entry, setEntry] = useState<Entry | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [revealed, setRevealed] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const cancelRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    let live = true;
    setEntry(null);
    setError(null);
    setRevealed(false);
    setConfirmDelete(false);
    api
      .getEntry(id)
      .then((e) => live && setEntry(e))
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
      setEntry(null); // drop decrypted secrets from React state when leaving
    };
  }, [id]);

  useEffect(() => {
    if (confirmDelete) cancelRef.current?.focus();
  }, [confirmDelete]);

  async function copy(field: SecretField, what: string) {
    try {
      await api.copySecret({ kind: "entry", id, field });
      onCopied(what);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  // Shortcuts that only make sense while viewing an entry.
  useEffect(() => {
    if (!entry) return;
    const onKey = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey) return;
      const k = e.key.toLowerCase();
      if (k === "e" && !e.shiftKey) {
        e.preventDefault();
        onEdit(entry);
      } else if (k === "c" && e.shiftKey && entry.secret.password) {
        e.preventDefault();
        copy("password", "password");
      } else if (k === "u" && e.shiftKey && entry.secret.username) {
        e.preventDefault();
        copy("username", "username");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  async function remove() {
    try {
      await api.deleteEntry(id);
      onDeleted();
    } catch (e) {
      setError(errorMessage(e));
      setConfirmDelete(false);
    }
  }

  if (error && !entry) {
    return (
      <p role="alert" className="border-3 border-danger bg-white px-4 py-3 font-semibold text-danger">
        {error}
      </p>
    );
  }
  if (!entry) return <p className="text-ink-soft">Decrypting…</p>;

  const s = entry.secret;
  return (
    <article aria-labelledby="entry-title">
      <header className="mb-6 flex items-start justify-between gap-4">
        <div className="min-w-0">
          <p className="label text-ink-soft!">Entry</p>
          <h2 id="entry-title" className="truncate text-3xl font-extrabold">
            {entry.title}
          </h2>
        </div>
        <div className="flex shrink-0 gap-2">
          <button type="button" className="btn" onClick={() => onEdit(entry)}>
            Edit <span className="kbd">Ctrl E</span>
          </button>
          <button type="button" className="btn" onClick={() => setConfirmDelete(true)}>
            Delete
          </button>
        </div>
      </header>

      {confirmDelete && (
        <div role="alertdialog" aria-labelledby="del-q" className="mb-6 border-3 border-danger bg-white p-4">
          <p id="del-q" className="mb-3 font-semibold">
            Delete “{entry.title}”? This can't be undone.
          </p>
          <div className="flex gap-2">
            <button type="button" className="btn btn-danger btn-sm" onClick={remove}>
              Delete forever
            </button>
            <button
              ref={cancelRef}
              type="button"
              className="btn btn-sm"
              onClick={() => setConfirmDelete(false)}
              onKeyDown={(e) => e.key === "Escape" && setConfirmDelete(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {error && (
        <p role="alert" className="mb-4 text-sm font-semibold text-danger">
          {error}
        </p>
      )}

      <dl className="panel divide-y-3 divide-ink">
        <Row label="Username" empty={!s.username}>
          <span className="truncate font-mono">{s.username}</span>
          <CopyButton label="username" hint="Ctrl Shift U" onClick={() => copy("username", "username")} />
        </Row>
        <Row label="Password" empty={!s.password}>
          <span className="truncate font-mono tracking-wider" aria-label={revealed ? undefined : "Password hidden"}>
            {revealed ? s.password : "•".repeat(Math.min(s.password.length, 16))}
          </span>
          <span className="flex shrink-0 gap-2">
            <button
              type="button"
              className="btn btn-sm"
              aria-pressed={revealed}
              onClick={() => setRevealed((r) => !r)}
            >
              {revealed ? "Hide" : "Show"}
            </button>
            <CopyButton label="password" hint="Ctrl Shift C" onClick={() => copy("password", "password")} />
          </span>
        </Row>
        <Row label="URL" empty={!s.url}>
          <span className="truncate">{s.url}</span>
          <CopyButton label="URL" onClick={() => copy("url", "URL")} />
        </Row>
        <Row label="Notes" empty={!s.notes}>
          <span className="whitespace-pre-wrap">{s.notes}</span>
          <CopyButton label="notes" onClick={() => copy("notes", "notes")} />
        </Row>
      </dl>
      <p className="mt-4 text-xs text-ink-soft">
        Created {new Date(entry.createdAt).toLocaleString()} · Updated {new Date(entry.updatedAt).toLocaleString()}
      </p>
    </article>
  );
}

function Row({ label, empty, children }: { label: string; empty: boolean; children: React.ReactNode }) {
  return (
    <div className="grid grid-cols-[7rem_1fr] items-center gap-4 px-4 py-3.5">
      <dt className="label mb-0!">{label}</dt>
      <dd className="flex min-w-0 items-center justify-between gap-3">
        {empty ? <span className="text-ink-soft/70 italic">Empty</span> : children}
      </dd>
    </div>
  );
}

function CopyButton({ label, hint, onClick }: { label: string; hint?: string; onClick: () => void }) {
  return (
    <button
      type="button"
      className="btn btn-sm shrink-0"
      onClick={onClick}
      aria-label={`Copy ${label}`}
      title={hint ? `Copy ${label} (${hint})` : `Copy ${label}`}
    >
      Copy
    </button>
  );
}
