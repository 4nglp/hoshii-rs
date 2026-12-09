import { useEffect, useRef, useState, type FormEvent } from "react";
import { api, type Entry, type EntryInput, type EntrySummary } from "../api";
import { errorMessage } from "../lib/errors";
import { loadOptions } from "../lib/generatorOptions";
import { PasswordInput } from "./PasswordInput";

interface Props {
  /** Present when editing. */
  initial?: Entry;
  onSaved: (s: EntrySummary) => void;
  onCancel: () => void;
}

const EMPTY: EntryInput = { title: "", secret: { username: "", password: "", url: "", notes: "" } };

export function EntryForm({ initial, onSaved, onCancel }: Props) {
  const [form, setForm] = useState<EntryInput>(() =>
    initial ? { title: initial.title, secret: { ...initial.secret } } : EMPTY,
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const titleRef = useRef<HTMLInputElement>(null);

  useEffect(() => titleRef.current?.focus(), []);

  const set = (k: keyof EntryInput["secret"]) => (e: { target: { value: string } }) =>
    setForm((f) => ({ ...f, secret: { ...f.secret, [k]: e.target.value } }));

  async function generate() {
    try {
      const pw = await api.generatePassword(loadOptions());
      setForm((f) => ({ ...f, secret: { ...f.secret, password: pw } }));
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function submit(e?: FormEvent) {
    e?.preventDefault();
    if (busy) return;
    if (!form.title.trim()) {
      setError("Give the entry a title.");
      titleRef.current?.focus();
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const saved = initial ? await api.updateEntry(initial.id, form) : await api.createEntry(form);
      onSaved(saved);
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  }

  return (
    <form
      onSubmit={submit}
      aria-labelledby="form-title"
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          onCancel();
        } else if (e.key === "Enter" && e.ctrlKey) {
          e.preventDefault();
          submit();
        }
      }}
    >
      <header className="mb-6">
        <p className="label text-ink-soft!">{initial ? "Edit entry" : "New entry"}</p>
        <h2 id="form-title" className="text-3xl font-extrabold">
          {initial ? initial.title : "Add a login"}
        </h2>
      </header>

      <div className="panel flex flex-col gap-5 p-5">
        <div>
          <label className="label" htmlFor="f-title">
            Title <span className="font-medium tracking-normal normal-case text-ink-soft">(searchable, not encrypted)</span>
          </label>
          <input
            ref={titleRef}
            id="f-title"
            className="input"
            value={form.title}
            maxLength={200}
            onChange={(e) => setForm((f) => ({ ...f, title: e.target.value }))}
            placeholder="e.g. GitHub"
            autoComplete="off"
          />
        </div>
        <div>
          <label className="label" htmlFor="f-user">
            Username
          </label>
          <input
            id="f-user"
            className="input font-mono"
            value={form.secret.username}
            onChange={set("username")}
            autoComplete="off"
            spellCheck={false}
          />
        </div>
        <div>
          <label className="label" htmlFor="f-pass">
            Password
          </label>
          <div className="flex gap-2">
            <div className="flex-1">
              <PasswordInput id="f-pass" value={form.secret.password} onChange={set("password")} />
            </div>
            <button type="button" className="btn btn-sm shrink-0 px-3" onClick={generate}>
              Generate
            </button>
          </div>
        </div>
        <div>
          <label className="label" htmlFor="f-url">
            URL
          </label>
          <input
            id="f-url"
            className="input"
            value={form.secret.url}
            onChange={set("url")}
            placeholder="https://"
            autoComplete="off"
            spellCheck={false}
          />
        </div>
        <div>
          <label className="label" htmlFor="f-notes">
            Notes
          </label>
          <textarea id="f-notes" className="input min-h-24 resize-y" value={form.secret.notes} onChange={set("notes")} />
        </div>
      </div>

      {error && (
        <p role="alert" className="mt-4 border-3 border-danger bg-white px-3 py-2 text-sm font-semibold text-danger">
          {error}
        </p>
      )}

      <div className="mt-6 flex gap-3">
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {busy ? "Saving…" : "Save"} <span className="kbd border-white! bg-majorelle-dk! text-white!">Ctrl ↵</span>
        </button>
        <button type="button" className="btn" onClick={onCancel}>
          Cancel <span className="kbd">Esc</span>
        </button>
      </div>
    </form>
  );
}
