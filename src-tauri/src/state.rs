//! Shared app state managed by Tauri.
//!
//! Lock order, everywhere: `session` before `clipboard`.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::clipboard::{ClipboardGuard, SystemClipboard};
use crate::session::Session;
use crate::settings::Settings;

pub struct AppState {
    session: Mutex<Session>,
    clipboard: Mutex<ClipboardGuard<SystemClipboard>>,
    pub vault_path: PathBuf,
    pub settings: Settings,
}

/// What the UI polls about once a second. Contains no secrets.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub vault_exists: bool,
    pub unlocked: bool,
    pub auto_lock_minutes: u32,
    pub lock_in_seconds: Option<u64>,
    pub clipboard_clear_in_ms: Option<u64>,
}

/// A poisoned lock only means another thread panicked mid-command; the data
/// (an `Option<Vault>`) is still consistent, so keep going rather than brick
/// the app.
fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn new(vault_path: PathBuf, settings: Settings) -> Self {
        let auto_lock = Duration::from_secs(u64::from(settings.auto_lock_minutes) * 60);
        Self {
            session: Mutex::new(Session::new(auto_lock)),
            clipboard: Mutex::new(ClipboardGuard::new(SystemClipboard)),
            vault_path,
            settings,
        }
    }

    pub fn session(&self) -> MutexGuard<'_, Session> {
        guard(&self.session)
    }

    pub fn clipboard(&self) -> MutexGuard<'_, ClipboardGuard<SystemClipboard>> {
        guard(&self.clipboard)
    }

    /// Lock the vault (zeroing the key) and clear any secret we put on the clipboard.
    pub fn lock_all(&self) {
        let mut session = self.session();
        session.lock();
        self.clipboard().clear_now();
    }

    /// Background heartbeat: auto-lock when idle, clear the clipboard when due.
    pub fn tick(&self, now: Instant) {
        let mut session = self.session();
        let locked = session.lock_if_idle(now);
        let mut clip = self.clipboard();
        if locked { clip.clear_now() } else { clip.tick(now) }
    }

    pub fn status(&self) -> Status {
        let now = Instant::now();
        let session = self.session();
        let clip = self.clipboard();
        Status {
            vault_exists: self.vault_path.is_file(),
            unlocked: session.is_unlocked(),
            auto_lock_minutes: self.settings.auto_lock_minutes,
            lock_in_seconds: session.lock_in(now).map(|d| d.as_secs_f64().ceil() as u64),
            clipboard_clear_in_ms: clip.clear_in(now).map(|d| d.as_millis() as u64),
        }
    }
}
