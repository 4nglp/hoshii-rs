//! Copy a secret to the clipboard and clear it after 20 s, but only if the
//! clipboard still holds what we put there (never wipe something the user
//! copied afterwards).

use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use crate::error::{CmdError, CmdResult};

pub const CLEAR_AFTER: Duration = Duration::from_secs(20);

/// The OS clipboard, abstracted so the timing logic is testable.
pub trait ClipboardBackend: Send {
    fn set_secret(&mut self, text: &str) -> Result<(), ()>;
    fn get_text(&mut self) -> Option<Zeroizing<String>>;
    fn clear(&mut self) -> Result<(), ()>;
}

/// The real clipboard via `arboard`. On Windows the text is flagged so it is
/// kept out of Clipboard History (Win+V) and cloud clipboard sync.
pub struct SystemClipboard;

impl ClipboardBackend for SystemClipboard {
    fn set_secret(&mut self, text: &str) -> Result<(), ()> {
        let mut cb = arboard::Clipboard::new().map_err(|_| ())?;
        #[cfg(windows)]
        {
            use arboard::SetExtWindows;
            cb.set().exclude_from_history().exclude_from_cloud().text(text).map_err(|_| ())
        }
        #[cfg(not(windows))]
        {
            cb.set_text(text).map_err(|_| ())
        }
    }

    fn get_text(&mut self) -> Option<Zeroizing<String>> {
        arboard::Clipboard::new().ok()?.get_text().ok().map(Zeroizing::new)
    }

    fn clear(&mut self) -> Result<(), ()> {
        arboard::Clipboard::new().and_then(|mut cb| cb.clear()).map_err(|_| ())
    }
}

struct Pending {
    value: Zeroizing<String>,
    clear_at: Instant,
}

pub struct ClipboardGuard<B: ClipboardBackend = SystemClipboard> {
    backend: B,
    pending: Option<Pending>,
}

impl<B: ClipboardBackend> ClipboardGuard<B> {
    pub fn new(backend: B) -> Self {
        Self { backend, pending: None }
    }

    /// Put `value` on the clipboard and schedule it to be cleared.
    pub fn copy(&mut self, value: Zeroizing<String>, now: Instant) -> CmdResult<Duration> {
        if value.is_empty() {
            return Err(CmdError::new("invalid_input", "Nothing to copy."));
        }
        self.backend
            .set_secret(&value)
            .map_err(|_| CmdError::new("clipboard", "Couldn't access the clipboard."))?;
        self.pending = Some(Pending { value, clear_at: now + CLEAR_AFTER });
        Ok(CLEAR_AFTER)
    }

    /// Time until the pending secret is cleared, if any.
    pub fn clear_in(&self, now: Instant) -> Option<Duration> {
        self.pending.as_ref().map(|p| p.clear_at.saturating_duration_since(now))
    }

    /// Called periodically: clears the clipboard once the timer is due.
    pub fn tick(&mut self, now: Instant) {
        if self.pending.as_ref().is_some_and(|p| now >= p.clear_at) {
            self.clear_now();
        }
    }

    /// Clear immediately (on lock / exit), if the secret is still there.
    pub fn clear_now(&mut self) {
        if let Some(p) = self.pending.take()
            && self.backend.get_text().is_some_and(|current| *current == *p.value)
        {
            let _ = self.backend.clear();
        }
        // `p.value` is zeroed when dropped here.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// In-memory clipboard shared with the test so it can "copy something else".
    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<Option<String>>>);

    impl ClipboardBackend for Fake {
        fn set_secret(&mut self, text: &str) -> Result<(), ()> {
            *self.0.lock().unwrap() = Some(text.to_owned());
            Ok(())
        }
        fn get_text(&mut self) -> Option<Zeroizing<String>> {
            self.0.lock().unwrap().clone().map(Zeroizing::new)
        }
        fn clear(&mut self) -> Result<(), ()> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    fn secret(s: &str) -> Zeroizing<String> {
        Zeroizing::new(s.to_owned())
    }

    #[test]
    fn clears_after_twenty_seconds() {
        let fake = Fake::default();
        let mut g = ClipboardGuard::new(fake.clone());
        let t0 = Instant::now();
        assert_eq!(g.copy(secret("hunter2"), t0).unwrap(), CLEAR_AFTER);
        assert_eq!(g.clear_in(t0 + Duration::from_secs(5)), Some(Duration::from_secs(15)));

        g.tick(t0 + Duration::from_secs(19));
        assert_eq!(fake.0.lock().unwrap().as_deref(), Some("hunter2"));

        g.tick(t0 + Duration::from_secs(20));
        assert_eq!(*fake.0.lock().unwrap(), None);
        assert_eq!(g.clear_in(t0), None);
    }

    #[test]
    fn leaves_clipboard_alone_if_user_copied_something_else() {
        let fake = Fake::default();
        let mut g = ClipboardGuard::new(fake.clone());
        let t0 = Instant::now();
        g.copy(secret("hunter2"), t0).unwrap();
        *fake.0.lock().unwrap() = Some("a recipe link".into());
        g.tick(t0 + CLEAR_AFTER);
        assert_eq!(fake.0.lock().unwrap().as_deref(), Some("a recipe link"));
        assert_eq!(g.clear_in(t0), None);
    }

    #[test]
    fn new_copy_restarts_the_timer() {
        let fake = Fake::default();
        let mut g = ClipboardGuard::new(fake.clone());
        let t0 = Instant::now();
        g.copy(secret("first"), t0).unwrap();
        g.copy(secret("second"), t0 + Duration::from_secs(10)).unwrap();
        g.tick(t0 + Duration::from_secs(25));
        assert_eq!(fake.0.lock().unwrap().as_deref(), Some("second"));
        g.tick(t0 + Duration::from_secs(30));
        assert_eq!(*fake.0.lock().unwrap(), None);
    }

    #[test]
    fn clear_now_on_lock() {
        let fake = Fake::default();
        let mut g = ClipboardGuard::new(fake.clone());
        g.copy(secret("hunter2"), Instant::now()).unwrap();
        g.clear_now();
        assert_eq!(*fake.0.lock().unwrap(), None);
    }

    #[test]
    fn refuses_empty_value() {
        let mut g = ClipboardGuard::new(Fake::default());
        assert_eq!(g.copy(secret(""), Instant::now()).unwrap_err().code, "invalid_input");
    }
}
