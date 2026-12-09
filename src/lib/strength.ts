// A small, dependency-free strength estimate for the master password hint.
// It is a guide, not a guarantee: it estimates brute-force entropy and
// penalises obvious patterns.

export interface Strength {
  score: 0 | 1 | 2 | 3 | 4;
  label: string;
  hint: string;
  bits: number;
}

const COMMON = [
  "password", "passw0rd", "123456", "qwerty", "azerty", "letmein", "admin", "welcome",
  "iloveyou", "dragon", "monkey", "abc123", "football", "hoshii", "master", "secret",
];

const SEQUENCES = ["abcdefghijklmnopqrstuvwxyz", "0123456789", "qwertyuiop", "asdfghjkl", "azertyuiop"];

export function charsetSize(pw: string): number {
  let pool = 0;
  if (/[a-z]/.test(pw)) pool += 26;
  if (/[A-Z]/.test(pw)) pool += 26;
  if (/[0-9]/.test(pw)) pool += 10;
  if (/[^A-Za-z0-9]/.test(pw)) pool += 33;
  if (/[^\x00-\x7f]/.test(pw)) pool += 100;
  return pool;
}

export function entropyBits(length: number, pool: number): number {
  return pool > 0 ? length * Math.log2(pool) : 0;
}

function effectiveLength(pw: string): number {
  const lower = pw.toLowerCase();
  let len = 0;
  for (let i = 0; i < lower.length; i++) {
    const prev = lower[i - 1];
    const c = lower[i];
    const repeat = c === prev;
    const seq = prev !== undefined && SEQUENCES.some((s) => s.includes(prev + c) || s.includes(c + prev));
    len += repeat || seq ? 0.25 : 1;
  }
  return len;
}

export function estimateStrength(pw: string): Strength {
  if (!pw) return { score: 0, label: "", hint: "Use a long passphrase you don't use anywhere else.", bits: 0 };

  let bits = entropyBits(effectiveLength(pw), charsetSize(pw));
  const lower = pw.toLowerCase();
  if (COMMON.some((w) => lower.includes(w))) bits *= 0.45;

  const score: Strength["score"] = bits < 28 ? 0 : bits < 40 ? 1 : bits < 60 ? 2 : bits < 80 ? 3 : 4;
  const label = ["Very weak", "Weak", "Fair", "Good", "Strong"][score];
  const hint =
    pw.length < 8
      ? "At least 8 characters. Longer is much better."
      : score <= 1
        ? "Easy to guess. Try four or more random words, e.g. “lantern-okra-velvet-tide”."
        : score === 2
          ? "Getting there. Add another word or a few more characters."
          : score === 3
            ? "A little longer and it's strong."
            : "Make sure you can remember it: it can't be recovered.";
  return { score, label, hint, bits: Math.round(bits) };
}
