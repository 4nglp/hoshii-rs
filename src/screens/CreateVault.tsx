import { useState, type FormEvent } from "react";
import { api, type Status } from "../api";
import { PasswordInput } from "../components/PasswordInput";
import { StrengthMeter } from "../components/StrengthMeter";
import { errorMessage } from "../lib/errors";
import { AuthShell } from "./AuthShell";

const MIN = 8;

export function CreateVault({ onCreated }: { onCreated: (s: Status) => void }) {
  const [pw, setPw] = useState("");
  const [confirm, setConfirm] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const tooShort = pw.length < MIN;
  const mismatch = confirm.length > 0 && confirm !== pw;
  const canSubmit = !busy && !tooShort && pw === confirm;

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!canSubmit) return;
    setBusy(true);
    setError(null);
    try {
      const s = await api.createVault(pw);
      setPw("");
      setConfirm("");
      onCreated(s);
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  }

  return (
    <AuthShell tagline="A local-first password vault. Nothing leaves this computer.">
      <form onSubmit={submit} noValidate>
        <h1 className="mb-1 text-2xl font-extrabold">Create your vault</h1>
        <p className="mb-6 text-sm text-ink-soft">
          Choose a master password. It encrypts everything and <strong className="text-ink">cannot be recovered</strong>{" "}
          if you forget it.
        </p>

        <label className="label" htmlFor="new-pw">
          Master password
        </label>
        <PasswordInput
          id="new-pw"
          label="master password"
          autoFocus
          value={pw}
          disabled={busy}
          onChange={(e) => setPw(e.target.value)}
          aria-describedby="new-pw-strength"
        />
        <div className="mt-2.5 mb-5">
          <StrengthMeter id="new-pw-strength" password={pw} />
        </div>

        <label className="label" htmlFor="confirm-pw">
          Confirm password
        </label>
        <PasswordInput
          id="confirm-pw"
          label="confirmation"
          value={confirm}
          disabled={busy}
          onChange={(e) => setConfirm(e.target.value)}
          aria-invalid={mismatch}
          aria-describedby={mismatch ? "confirm-err" : undefined}
        />
        {mismatch && (
          <p id="confirm-err" className="mt-1.5 text-sm font-semibold text-danger">
            Passwords don't match.
          </p>
        )}

        {error && (
          <p role="alert" className="mt-5 border-3 border-danger bg-white px-3 py-2 text-sm font-semibold text-danger">
            {error}
          </p>
        )}

        <button type="submit" className="btn btn-primary mt-6 w-full py-3 text-lg" disabled={!canSubmit}>
          {busy ? "Deriving your key…" : "Create vault"}
        </button>
        {busy && (
          <p className="mt-3 text-center text-xs text-ink-soft" aria-live="polite">
            Tuning Argon2id to this machine. This takes a couple of seconds.
          </p>
        )}
      </form>
    </AuthShell>
  );
}
