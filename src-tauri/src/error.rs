//! The error shape sent to the webview: a stable `code` and a user-safe
//! `message`. Storage, serde and I/O details never cross the IPC boundary;
//! they are logged to stderr in debug builds only.

use hoshii_core::Error;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CmdError {
    pub code: &'static str,
    pub message: String,
}

pub type CmdResult<T> = Result<T, CmdError>;

impl CmdError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }

    pub fn locked() -> Self {
        Self::new("locked", "The vault is locked.")
    }

    pub fn internal() -> Self {
        Self::new("internal", "Something went wrong. Please try again.")
    }
}

impl From<Error> for CmdError {
    fn from(e: Error) -> Self {
        let (code, msg): (&'static str, String) = match &e {
            Error::WrongPassword => ("wrong_password", "Wrong master password.".into()),
            Error::VaultExists => ("vault_exists", "A vault already exists.".into()),
            Error::VaultNotFound => ("vault_not_found", "No vault found. Create one first.".into()),
            Error::EntryNotFound => ("not_found", "That entry no longer exists.".into()),
            Error::InvalidInput(m) => ("invalid_input", capitalise(m)),
            Error::Tampered => (
                "tampered",
                "This data failed its integrity check. The vault file may be damaged or modified.".into(),
            ),
            Error::UnsupportedSchema(_) => (
                "unsupported",
                "This vault was made by a newer version of Hoshii.".into(),
            ),
            Error::CorruptMeta => ("tampered", "The vault file is damaged.".into()),
            Error::Crypto | Error::Storage(_) | Error::Serde(_) | Error::Io(_) => {
                #[cfg(debug_assertions)]
                eprintln!("[hoshii] internal error: {e:?}");
                return Self::internal();
            }
        };
        Self::new(code, msg)
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect::<String>() + ".",
        None => String::new(),
    }
}
