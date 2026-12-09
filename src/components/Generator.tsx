import { useCallback, useEffect, useState } from "react";
import { api, type GeneratorOptions } from "../api";
import { errorMessage } from "../lib/errors";
import { loadOptions, saveOptions } from "../lib/generatorOptions";
import { entropyBits } from "../lib/strength";

const SETS: { key: keyof Omit<GeneratorOptions, "length">; label: string; sample: string; size: number }[] = [
  { key: "upper", label: "Uppercase", sample: "A–Z", size: 26 },
  { key: "lower", label: "Lowercase", sample: "a–z", size: 26 },
  { key: "digits", label: "Digits", sample: "0–9", size: 10 },
  { key: "symbols", label: "Symbols", sample: "!@#$", size: 27 },
];

export function Generator({ onCopied, onClose }: { onCopied: (what: string) => void; onClose: () => void }) {
  const [opts, setOpts] = useState<GeneratorOptions>(loadOptions);
  const [pw, setPw] = useState("");
  const [error, setError] = useState<string | null>(null);

  const generate = useCallback(async (o: GeneratorOptions) => {
    try {
      setPw(await api.generatePassword(o));
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    }
  }, []);

  useEffect(() => {
    saveOptions(opts);
    generate(opts);
  }, [opts, generate]);

  // Drop the generated password from state when the panel closes.
  useEffect(() => () => setPw(""), []);

  const pool = SETS.reduce((n, s) => n + (opts[s.key] ? s.size : 0), 0);
  const bits = Math.round(entropyBits(opts.length, pool));
  const onlyOne = SETS.filter((s) => opts[s.key]).length === 1;

  async function copy() {
    try {
      await api.copySecret({ kind: "text", value: pw });
      onCopied("generated password");
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  const setLength = (n: number) => setOpts((o) => ({ ...o, length: Math.max(4, Math.min(128, n || 4)) }));

  return (
    <section
      aria-labelledby="gen-title"
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          onClose();
        }
      }}
    >
      <header className="mb-6">
        <p className="label text-ink-soft!">Tool</p>
        <h2 id="gen-title" className="text-3xl font-extrabold">
          Password generator
        </h2>
      </header>

      <div className="panel p-5">
        <output
          aria-live="polite"
          aria-label="Generated password"
          className="block min-h-16 border-3 border-ink bg-white px-4 py-3 font-mono text-xl break-all"
        >
          {pw.split("").map((c, i) => (
            <span
              key={i}
              className={
                /[0-9]/.test(c)
                  ? "text-majorelle"
                  : /[^A-Za-z0-9]/.test(c)
                    ? "font-extrabold underline decoration-saffron decoration-[3px] underline-offset-4"
                    : ""
              }
            >
              {c}
            </span>
          ))}
        </output>
        <p className="mt-2 text-sm text-ink-soft">
          ≈ <strong className="text-ink">{bits} bits</strong> of entropy ·{" "}
          {bits >= 100 ? "excellent" : bits >= 80 ? "strong" : bits >= 60 ? "fair" : "weak"}
        </p>

        <div className="mt-4 flex gap-3">
          <button type="button" className="btn btn-primary" onClick={copy} disabled={!pw}>
            Copy
          </button>
          <button type="button" className="btn" onClick={() => generate(opts)}>
            Regenerate
          </button>
        </div>

        <hr className="my-6 border-t-3 border-ink" />

        <label className="label" htmlFor="gen-len">
          Length
        </label>
        <div className="flex items-center gap-4">
          <input
            id="gen-len"
            type="range"
            min={8}
            max={64}
            value={Math.min(opts.length, 64)}
            onChange={(e) => setLength(+e.target.value)}
            className="flex-1 accent-majorelle"
          />
          <input
            type="number"
            aria-label="Length (number)"
            min={4}
            max={128}
            value={opts.length}
            onChange={(e) => setLength(+e.target.value)}
            className="input w-20 text-center font-mono"
          />
        </div>

        <fieldset className="mt-5">
          <legend className="label">Characters</legend>
          <div className="grid grid-cols-2 gap-2">
            {SETS.map((s) => {
              const on = opts[s.key];
              return (
                <label
                  key={s.key}
                  className={`flex cursor-pointer items-center gap-3 border-3 border-ink px-3 py-2 ${on ? "bg-white" : ""} has-[:focus-visible]:outline-3 has-[:focus-visible]:outline-offset-3 has-[:focus-visible]:outline-majorelle`}
                >
                  <input
                    type="checkbox"
                    className="size-4 accent-majorelle focus-visible:outline-none"
                    checked={on}
                    // Keep at least one set selected.
                    disabled={on && onlyOne}
                    onChange={(e) => setOpts((o) => ({ ...o, [s.key]: e.target.checked }))}
                  />
                  <span className="font-semibold">{s.label}</span>
                  <span className="ml-auto font-mono text-sm text-ink-soft">{s.sample}</span>
                </label>
              );
            })}
          </div>
        </fieldset>
      </div>

      {error && (
        <p role="alert" className="mt-4 text-sm font-semibold text-danger">
          {error}
        </p>
      )}
    </section>
  );
}
