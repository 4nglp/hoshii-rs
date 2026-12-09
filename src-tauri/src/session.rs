//! The unlocked session and its idle timer. Pure logic, no Tauri types, so it
//! can be unit-tested.

use std::time::{Duration, Instant};

use hoshii_core::Vault;

use crate::error::{CmdError, CmdResult};

pub struct Session {
    vault: Option<Vault>,
    last_activity: Instant,
    auto_lock: Duration,
}

impl Session {
    pub fn new(auto_lock: Duration) -> Self {
        Self { vault: None, last_activity: Instant::now(), auto_lock }
    }

    pub fn is_unlocked(&self) -> bool {
        self.vault.is_some()
    }

    /// Install a freshly unlocked vault, replacing (and wiping) any previous one.
    pub fn set_unlocked(&mut self, vault: Vault) {
        self.vault = Some(vault);
        self.last_activity = Instant::now();
    }

    /// Drop the vault, which zeroes its key. Returns whether it was unlocked.
    pub fn lock(&mut self) -> bool {
        self.vault.take().is_some()
    }

    /// Record user activity (resets the idle timer) if unlocked.
    pub fn touch(&mut self) {
        if self.vault.is_some() {
            self.last_activity = Instant::now();
        }
    }

    /// Borrow the vault for a command, counting it as activity.
    pub fn vault(&mut self) -> CmdResult<&Vault> {
        match self.vault {
            Some(ref v) => {
                self.last_activity = Instant::now();
                Ok(v)
            }
            None => Err(CmdError::locked()),
        }
    }

    /// Time left before auto-lock, or `None` when locked.
    pub fn lock_in(&self, now: Instant) -> Option<Duration> {
        self.vault
            .as_ref()
            .map(|_| self.auto_lock.saturating_sub(now.saturating_duration_since(self.last_activity)))
    }

    /// Lock if idle for longer than the auto-lock period. Returns whether it locked.
    pub fn lock_if_idle(&mut self, now: Instant) -> bool {
        if self.lock_in(now) == Some(Duration::ZERO) { self.lock() } else { false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hoshii_core::{KdfParams, SecretString};

    fn unlocked(auto_lock: Duration) -> (tempfile::TempDir, Session) {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::create(
            &dir.path().join("v.hoshii"),
            &SecretString::from("password123".to_owned()),
            KdfParams::INSECURE_FOR_TESTS,
        )
        .unwrap();
        let mut s = Session::new(auto_lock);
        s.set_unlocked(vault);
        (dir, s)
    }

    #[test]
    fn locked_session_refuses_access() {
        let mut s = Session::new(Duration::from_secs(300));
        assert!(!s.is_unlocked());
        assert_eq!(s.vault().unwrap_err().code, "locked");
        assert_eq!(s.lock_in(Instant::now()), None);
    }

    #[test]
    fn auto_locks_after_idle_period() {
        let (_d, mut s) = unlocked(Duration::from_secs(300));
        let t0 = Instant::now();
        assert!(!s.lock_if_idle(t0 + Duration::from_secs(299)));
        assert!(s.is_unlocked());
        assert!(s.lock_if_idle(t0 + Duration::from_secs(301)));
        assert!(!s.is_unlocked());
        assert!(s.vault().is_err());
    }

    #[test]
    fn activity_resets_the_timer() {
        let (_d, mut s) = unlocked(Duration::from_millis(200));
        std::thread::sleep(Duration::from_millis(120));
        s.vault().unwrap(); // a command counts as activity
        assert!(!s.lock_if_idle(Instant::now() + Duration::from_millis(120)));
        assert!(s.lock_if_idle(Instant::now() + Duration::from_millis(250)));
    }

    #[test]
    fn manual_lock() {
        let (_d, mut s) = unlocked(Duration::from_secs(300));
        assert!(s.lock());
        assert!(!s.lock());
        assert!(!s.is_unlocked());
    }
}
