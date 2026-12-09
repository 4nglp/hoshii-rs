import type { GeneratorOptions } from "../api";

// Only the *options* are remembered (never a generated password).
const KEY = "hoshii.generator";

export const DEFAULT_OPTIONS: GeneratorOptions = { length: 20, upper: true, lower: true, digits: true, symbols: true };

export function loadOptions(): GeneratorOptions {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return { ...DEFAULT_OPTIONS, ...JSON.parse(raw) };
  } catch {
    /* ignore */
  }
  return DEFAULT_OPTIONS;
}

export function saveOptions(o: GeneratorOptions) {
  try {
    localStorage.setItem(KEY, JSON.stringify(o));
  } catch {
    /* ignore */
  }
}
