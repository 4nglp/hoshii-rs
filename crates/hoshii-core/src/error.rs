//! The single error type of the core.
//!
//! `Display` strings are written to be safe to show a user: they never contain
//! secrets, key material, or low-level crypto details. The wrapped storage and
//! serde errors are only reachable through `Debug` / `source()` for logging.

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The master password did not decrypt the vault verifier.
    #[error("wrong master password")]
    WrongPassword,

    /// `create` was called where a vault already exists.
    #[error("a vault already exists at this location")]
    VaultExists,

    /// `unlock` was called where no vault exists.
    #[error("no vault found")]
    VaultNotFound,

    #[error("entry not found")]
    EntryNotFound,

    /// Authenticated decryption failed: the data was modified or corrupted.
    #[error("vault data is corrupted or has been tampered with")]
    Tampered,

    /// Encryption, key derivation or the OS random source failed.
    #[error("a cryptographic operation failed")]
    Crypto,

    /// Caller input was rejected (message is static and secret-free).
    #[error("{0}")]
    InvalidInput(&'static str),

    /// The vault file was written by a newer (or unknown) Hoshii version.
    #[error("unsupported vault format version {0}")]
    UnsupportedSchema(i64),

    /// Required metadata is missing or malformed.
    #[error("vault metadata is corrupted")]
    CorruptMeta,

    #[error("storage error")]
    Storage(#[from] rusqlite::Error),

    #[error("failed to (de)serialise entry data")]
    Serde(#[from] serde_json::Error),

    #[error("filesystem error")]
    Io(#[from] std::io::Error),
}
