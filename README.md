# 欲しい Hoshii

**A small, local-first password vault for the desktop, written in Rust and Tauri 2.**

Hoshii keeps your logins in one encrypted file on your own disk. There is no server, no account and no network code: the app never makes a network request.

It is a ground-up remake of [Hoshii-py](https://github.com/4nglp/Hoshii-py) (Python, Fernet, SQLite). The rewrite moves all cryptography into a small, tested Rust library, where keys can be wiped from memory, and wraps it in a locked-down Tauri shell with a React UI.

| Create vault | Lock screen |
| --- | --- |
| ![Create vault screen with strength meter](docs/screenshots/create-vault.png) | ![Lock screen](docs/screenshots/lock-screen.png) |
| **Entry view and copy countdown** | **Password generator** |
| ![Entry view with the clipboard countdown toast](docs/screenshots/entry-copied.png) | ![Password generator panel](docs/screenshots/generator.png) |

## Features

- **One master password.** It derives the key with Argon2id, tuned to about 0.5 s on your machine. The password is never stored, and neither is any hash of it.
- **Per-entry encryption.** Each entry is encrypted with XChaCha20-Poly1305 and a fresh random nonce. Tampering with the vault file is detected, not silently accepted.
- **Instant search.** Results update as you type. Titles stay unencrypted to make this possible (see [the trade-off](#the-title-trade-off)).
- **Copy without exposure.** Copying an entry's password reads it in Rust, so it is never sent to the UI just to be copied. The clipboard clears after 20 s, but only if it still holds what Hoshii put there. On Windows, copied secrets are kept out of Clipboard History (Win+V) and cloud clipboard sync.
- **Auto-lock** after 5 idle minutes (configurable), on demand with Ctrl L, and on exit. Locking wipes the key from memory.
- **Password generator** with a length setting, four character sets and an entropy readout. It uses the OS's cryptographic random generator, and every selected set is guaranteed to appear.
- **Keyboard first.** Every action has a keyboard path and focus is always visible. See [shortcuts](#keyboard-shortcuts).

## Download

Get the Windows installer from the **[download page](https://4nglp.github.io/hoshii-rs/)** or the [latest release](https://github.com/4nglp/hoshii-rs/releases/latest). It is a 2 MB per-user installer that needs no admin rights.

The installer isn't code-signed yet, so SmartScreen may warn on first run ("More info → Run anyway"). Each release publishes the installer's SHA-256 so you can check it with `Get-FileHash`.

## Running it

### Prerequisites (Windows 11)

| Tool | Notes |
| --- | --- |
| [Rust](https://rustup.rs) stable, `x86_64-pc-windows-msvc` | Tested with 1.100 |
| Visual Studio Build Tools 2022 | the **Desktop development with C++** workload |
| WebView2 Runtime | Preinstalled on Windows 11 |
| Node.js 20+ | Tested with 24 |

The Tauri CLI is a dev dependency of the project, so nothing else needs to be installed globally.

> PowerShell blocks `npm.ps1` on some setups. Use `npm.cmd` / `npx.cmd` as shown below.

### Develop

```powershell
npm.cmd install
npm.cmd run tauri dev
```

The first build takes a few minutes, because dependencies are compiled with optimizations even in dev builds (see the note below). Later runs start in seconds.

### Test and lint

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
npx.cmd tsc --noEmit -p .
```

### Release build

```powershell
npm.cmd run tauri build
```

This produces `target/release/bundle/nsis/Hoshii_<version>_x64-setup.exe`, a 2.2 MB per-user installer. The first run downloads NSIS.

### Publishing a release

1. Bump `version` in `src-tauri/tauri.conf.json`.
2. Push a matching tag, for example `v0.2.0`.

`.github/workflows/release.yml` then runs the tests and clippy, builds the installer, and publishes a GitHub Release. The asset always has the stable name `Hoshii_x64-setup.exe`, plus a `.sha256` file.

The download page in `site/` (plain HTML and CSS, no build step) is deployed to GitHub Pages by `.github/workflows/pages.yml`. Its button always points to `/releases/latest/download/Hoshii_x64-setup.exe`.

### Where things live

| What | Path |
| --- | --- |
| Vault | `%APPDATA%\dev.4nglp.hoshii\vault.hoshii` |
| Settings | `%APPDATA%\dev.4nglp.hoshii\settings.json` |

`settings.json` is created on first run with `{"autoLockMinutes": 5}`. Edit it (1–240) and restart Hoshii.

In debug builds only, setting `HOSHII_DEV_DATA_DIR` points the app at another folder, which is handy for trying things without touching your real vault.

To see the Argon2id parameters Hoshii would choose on your machine, run:

```powershell
cargo run --release -p hoshii-core --example calibrate
```

## Architecture

```
hoshii-rs/
├─ crates/hoshii-core/   Pure library: crypto, storage, generator. No Tauri, no UI, no network.
│   ├─ kdf.rs            Argon2id derivation and one-time calibration
│   ├─ crypto.rs         XChaCha20-Poly1305 seal/open
│   ├─ vault.rs          Vault API: create, unlock, CRUD, search (the only type holding the key)
│   ├─ store.rs          SQLite (rusqlite, bundled); stores opaque blobs only
│   ├─ generator.rs      CSPRNG password generator
│   └─ error.rs          One thiserror enum with user-safe messages
├─ src-tauri/            Thin command layer
│   ├─ commands.rs       The 12 commands, nothing else
│   ├─ session.rs        Unlocked vault plus idle timer
│   ├─ clipboard.rs      Copy and clear-if-unchanged
│   ├─ state.rs          Shared state and the heartbeat tick
│   └─ capabilities/     Grants the webview exactly those 12 commands
└─ src/                  React + TypeScript + Tailwind UI
    └─ api.ts            The only file that calls invoke()
```

All the security-relevant logic is in `hoshii-core`, where it can be unit-tested without a window. The Tauri crate only maps commands onto it. The UI holds no keys and makes no security decisions. Locking, the idle timer and clearing the clipboard all happen in Rust, so they still work if the webview hangs.

### Cryptography

| Piece | Choice | Detail |
| --- | --- | --- |
| Key derivation | **Argon2id** v1.3 | 64 MiB of memory, 1 lane. The number of passes is calibrated once when the vault is created, to reach about 0.5 s (13 passes ≈ 480 ms on the development machine). The salt is 16 random bytes. Salt and parameters are stored in `meta`. |
| Encryption | **XChaCha20-Poly1305** | A 256-bit key and a fresh random 24-byte nonce for every encryption, including every update. A 192-bit nonce is large enough to pick at random safely, so there is no counter to persist or to get wrong across devices later. |
| Entry payload | JSON `{username, password, url, notes}` | Serialized, then sealed as one blob |
| Associated data | `hoshii/entry/v1 ‖ id ‖ title` | Binds each ciphertext to its row and title. Swapping blobs between rows, or renaming a title directly in the file, fails decryption. |
| Unlock check | Encrypted **verifier** | A known constant, sealed under the derived key, stored in `meta`. Unlocking means it decrypts. Neither the password nor a hash of it is ever stored. |
| Randomness | OS CSPRNG (`OsRng`) | Used for salts, nonces and generated passwords |

The crates used are RustCrypto's `argon2` and `chacha20poly1305`, plus `zeroize` and `secrecy`.

Tampering with the KDF parameters in the vault file cannot weaken the key without detection. A different parameter set derives a different key, so the verifier fails and the vault doesn't open. Values outside sane bounds are rejected before any derivation runs.

**Why per-entry encryption instead of SQLCipher?** The scheme stays visible and testable: every property in the table above has a unit test. It also produces exactly the shape a zero-knowledge sync needs: self-contained ciphertext rows that a server can store without understanding them.

### Database

```sql
meta(key TEXT PRIMARY KEY, value BLOB)
  -- schema_version, kdf_params, kdf_salt, verifier_ciphertext, verifier_nonce
entries(id TEXT PRIMARY KEY, title TEXT, ciphertext BLOB, nonce BLOB,
        created_at INTEGER, updated_at INTEGER)
```

SQLite runs with WAL, `synchronous=FULL` and `secure_delete=ON`, so deleted rows are overwritten rather than left in free pages. A vault with a newer `schema_version` is refused instead of being misread.

### The title trade-off

Titles are stored in plaintext so that search is instant and works without decrypting every row.

- **What this costs:** anyone holding the vault file can see the *names* of your entries, for example "GitHub" or "Bank". They cannot see usernames, passwords, URLs or notes.
- **What still protects the title:** it is part of each entry's associated data, so an attacker can read it but cannot change it without detection.
- **What to do about it:** if a title itself is sensitive, give it a neutral name.

Encrypted titles with in-memory search are a straightforward later change.

### Memory handling

- **The key:** the derived key lives in a `secrecy::SecretBox`, which zeroes it on drop and never prints it in `Debug` output.
- **Unlocked state:** the vault exists only inside an `Option<Vault>` in the session. Locking drops that value, so the key is wiped on manual lock, auto-lock and app exit.
- **Decrypted data in Rust:** plaintext buffers are `Zeroizing<Vec<u8>>`, and `EntrySecret` is `ZeroizeOnDrop` with a redacted `Debug`. The password you type is wrapped in a `SecretString` as soon as it reaches Rust.
- **Errors:** the UI gets only a stable `code` and a user-safe `message`. Storage, serde and I/O details are logged in debug builds and never sent to the webview.

Honest limits:

- **Copies outside Rust's control.** Text you type, and any value the UI displays, exist as JavaScript strings, and so do the IPC buffers that carry them. Those can't be zeroized and linger until garbage collection. The unlocked UI unmounts on lock, which drops its references.
- **A transient JSON copy.** `serde_json` may leave a short-lived copy of the entry JSON that isn't zeroed.
- **Disk.** Memory can be swapped to disk or captured in a crash dump.

### Tauri hardening

- **Capabilities:** the only capability grants the main window `allow-<command>` for exactly the 12 Hoshii commands. There is no `core:default`, filesystem, shell, opener, event or plugin access. Calling anything else from the webview is rejected; this was checked against the running app.
- **Command list:** `create_vault`, `unlock`, `lock`, `status`, `list_entries`, `get_entry`, `create_entry`, `update_entry`, `delete_entry`, `search`, `generate_password`, `copy_secret`.
- **Content Security Policy:** `default-src 'self'`, no remote origins, `connect-src` limited to Tauri's IPC, and `object-src 'none'`. Fonts are bundled locally.
- **Webview settings:** `freezePrototype` is on and `withGlobalTauri` is off.
- **Slow work off the UI thread:** Argon2 runs on a blocking thread pool, so the UI never freezes.

## Threat model

### Hoshii protects against

- **A stolen or copied disk, backup, or vault file.** Without the master password, an attacker gets ciphertext, a salt and KDF parameters. Every guess costs a full Argon2id derivation: 64 MiB of memory and about half a second on a desktop CPU. That makes large-scale guessing slow, and much slower on GPUs than a plain hash would be.
- **Modification of the vault file.** Edited ciphertext, swapped rows, renamed titles and downgraded KDF parameters are all detected. Hoshii reports damaged data instead of decrypting it.
- **Secrets lingering on the clipboard.** Copied values are cleared after 20 s and on lock, and on Windows they are kept out of clipboard history and cloud sync.
- **A walk-away unlocked session.** Hoshii auto-locks after N idle minutes and wipes the key.

### Hoshii does not protect against

- **Malware, a keylogger or a remote-access tool while the vault is unlocked**, or even while you type the master password. Anything running as your user can read the screen, the clipboard, keystrokes and process memory.
- **A weak master password.** Argon2id slows guessing down but cannot save "password1". The strength meter is only a guide.
- **A compromised OS, a malicious WebView2 runtime, or physical access to the unlocked, running machine.**
- **Leaking entry titles.** Titles are readable by design; see [the title trade-off](#the-title-trade-off).
- **Forgetting the master password.** There is no recovery, by design. Back up the vault file, and remember the password.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Ctrl F or / | Focus search |
| ↑ ↓ / Home End | Browse entries |
| Ctrl N | New entry |
| Ctrl E | Edit the open entry |
| Ctrl Shift C | Copy password |
| Ctrl Shift U | Copy username |
| Ctrl G | Password generator |
| Ctrl L | Lock now |
| Ctrl Enter | Save the form |
| Esc | Cancel or close |

## Design

The look is a small manga-inspired desktop app, matching my portfolio:

- **Palette:** cool paper `#e9ecf2`, indigo ink `#171a33`, a Majorelle blue `#3d35d6` accent, and saffron `#f2b417` used sparingly. Saffron marks only the clipboard countdown, active toggles, symbol underlines and notices.
- **Shapes:** 3px ink borders, square panels with hard offset shadows, and a halftone screentone with speed lines behind the lock screen.
- **Type:** Bricolage Grotesque, bundled locally. The 欲しい wordmark uses Yu Gothic, with a Majorelle offset that looks like print misregistration.
- **Accessibility:** a visible focus ring everywhere, labelled controls, and live regions for errors and countdowns. Motion is turned off when the OS asks for reduced motion.

## Testing

There are 40 Rust unit tests.

**Core crate (28):**
- encryption round trip;
- wrong key or wrong password rejected;
- every byte of the ciphertext tampered, one at a time, is rejected;
- tampered nonce or associated data rejected;
- title rename, row swap and KDF downgrade detected;
- future schema version refused;
- nonces unique across 10,000 encryptions and across entry updates;
- no plaintext in the vault or WAL files;
- generator charset, length and class coverage;
- search, update and delete.

**App crate (12):**
- idle auto-lock timing, and activity resetting the timer;
- clipboard clears after 20 s, is left alone if you copied something else, and clears on lock;
- settings clamping;
- the command error mapping never leaking internals;
- the copy-command input format.

The whole flow (create, unlock, add, search, copy, auto-clear, edit, lock, wrong password, delete) was also driven end to end against the running app through WebView2's DevTools protocol.

## Roadmap

**v2: encrypted export and import**
- Export the vault as a single file of the same ciphertext rows plus `meta`. Optionally re-wrap it under a separate export password.
- Import merges by entry `id`, using `updated_at` to resolve conflicts.

**v2: zero-knowledge sync through Supabase**
- The server stores only what is already on disk: `id`, the ciphertext and nonce, timestamps, and the vault's salt, KDF parameters and verifier. Postgres row-level security keeps it to one user.
- Keys never leave the device. The Supabase account password is separate from the master password, and the server can't decrypt anything.
- Random XChaCha nonces mean devices need no shared counter. Associated data already binds each blob to its id.
- Sync is last-writer-wins on `updated_at`, with soft-delete tombstones so deletions propagate. Titles would move inside the ciphertext before any sync ships.
- The core already separates storage of opaque rows from crypto, so this is a new storage backend and sync loop, not a redesign.

**Later**
- Change the master password: re-derive and re-encrypt in one transaction.
- Lock when the window is minimized or the session locks.
- Encrypted titles.
- Optional TOTP fields.
