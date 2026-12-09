import { useEffect, useRef, useState, type FormEvent } from "react";
import { api, type Status } from "../api";
import { PasswordInput } from "../components/PasswordInput";
import { errorCode, errorMessage } from "../lib/errors";
import { AuthShell } from "./AuthShell";

interface Props {
  onUnlocked: (s: Status) => void;
  /** Set when the vault locked itself after being idle. */
  autoLockedAfter: number | null;
}

export function LockScreen({ onUnlocked, autoLockedAfter }: Props) {
  const [pw, setPw] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [shakeKey, setShakeKey] = useState(0);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!busy) input.current?.focus();
  }, [busy]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!pw || busy) return;
    setBusy(true);
    setError(null);
    try {
      const s = await api.unlock(pw);
      setPw("");
      onUnlocked(s);
    } catch (err) {
      setError(
        errorCode(err) === "wrong_password"
          ? "Wrong master password. Check Caps Lock and try again."
          : errorMessage(err),
      );
      setPw("");
      setShakeKey((k) => k + 1);
      setBusy(false);
    }
  }

  return (
    <AuthShell tagline="Locked. Your vault is encrypted on disk.">
      <form onSubmit={submit} key={shakeKey} className={shakeKey ? "shake" : ""}>
        <h1 className="mb-5 text-2xl font-extrabold">Unlock</h1>

        {autoLockedAfter !== null && !error && (
          <p className="mb-4 border-l-[6px] border-saffron bg-white px-3 py-2 text-sm font-medium" role="status">
            Locked automatically after {autoLockedAfter} minute{autoLockedAfter === 1 ? "" : "s"} of inactivity.
          </p>
        )}

        <label className="label" htmlFor="unlock-pw">
          Master password
        </label>
        <PasswordInput
          ref={input}
          id="unlock-pw"
          label="master password"
          value={pw}
          disabled={busy}
          onChange={(e) => setPw(e.target.value)}
          aria-invalid={!!error}
          aria-describedby={error ? "unlock-err" : undefined}
        />

        {error && (
          <p
            id="unlock-err"
            role="alert"
            className="mt-4 border-3 border-danger bg-white px-3 py-2 text-sm font-semibold text-danger"
          >
            {error}
          </p>
        )}

        <button type="submit" className="btn btn-primary mt-6 w-full py-3 text-lg" disabled={!pw || busy}>
          {busy ? "Unlocking…" : "Unlock"}
        </button>
      </form>
    </AuthShell>
  );
}
