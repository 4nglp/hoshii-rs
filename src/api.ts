// Typed wrappers for the Hoshii Tauri commands. This is the only file that
// calls `invoke`; the rest of the UI goes through these functions.
import { invoke } from "@tauri-apps/api/core";

export interface Status {
  vaultExists: boolean;
  unlocked: boolean;
  autoLockMinutes: number;
  /** Seconds until auto-lock, when unlocked. */
  lockInSeconds: number | null;
  /** Milliseconds until the clipboard is cleared, when a secret is on it. */
  clipboardClearInMs: number | null;
}

export interface EntrySummary {
  id: string;
  title: string;
  createdAt: number;
  updatedAt: number;
}

export interface EntrySecret {
  username: string;
  password: string;
  url: string;
  notes: string;
}

export interface Entry extends EntrySummary {
  secret: EntrySecret;
}

export interface EntryInput {
  title: string;
  secret: EntrySecret;
}

export interface GeneratorOptions {
  length: number;
  upper: boolean;
  lower: boolean;
  digits: boolean;
  symbols: boolean;
}

export type SecretField = "username" | "password" | "url" | "notes";

export type CopySource =
  | { kind: "entry"; id: string; field: SecretField }
  | { kind: "text"; value: string };

export interface CopyResult {
  clearInMs: number;
}

/** Error shape returned by every command. `code` is stable; `message` is user-safe. */
export interface ApiError {
  code:
    | "wrong_password"
    | "locked"
    | "vault_exists"
    | "vault_not_found"
    | "not_found"
    | "invalid_input"
    | "tampered"
    | "unsupported"
    | "clipboard"
    | "internal";
  message: string;
}

export function isApiError(e: unknown): e is ApiError {
  return typeof e === "object" && e !== null && "code" in e && "message" in e;
}

export const api = {
  createVault: (password: string) => invoke<Status>("create_vault", { password }),
  unlock: (password: string) => invoke<Status>("unlock", { password }),
  lock: () => invoke<Status>("lock"),
  status: (touch = false) => invoke<Status>("status", { touch }),

  listEntries: () => invoke<EntrySummary[]>("list_entries"),
  search: (query: string) => invoke<EntrySummary[]>("search", { query }),
  getEntry: (id: string) => invoke<Entry>("get_entry", { id }),
  createEntry: (input: EntryInput) => invoke<EntrySummary>("create_entry", { input }),
  updateEntry: (id: string, input: EntryInput) => invoke<EntrySummary>("update_entry", { id, input }),
  deleteEntry: (id: string) => invoke<void>("delete_entry", { id }),

  generatePassword: (options: GeneratorOptions) => invoke<string>("generate_password", { options }),
  copySecret: (source: CopySource) => invoke<CopyResult>("copy_secret", { source }),
};
