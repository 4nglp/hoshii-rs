//! Entry types exchanged with callers.

use std::fmt;

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// The encrypted part of an entry. Serialised to JSON, then sealed as one blob.
/// Wiped from memory on drop; `Debug` never prints the values.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct EntrySecret {
    // Per-field defaults: a struct-level `#[serde(default)]` would need to move
    // out of a `Drop` type, which `ZeroizeOnDrop` forbids.
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub notes: String,
}

impl fmt::Debug for EntrySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EntrySecret { <redacted> }")
    }
}

/// What a caller supplies to create or update an entry.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntryInput {
    /// Stored in plaintext so the vault can be searched while locked rows stay
    /// encrypted. Integrity-protected: it is bound into the entry's AEAD.
    pub title: String,
    pub secret: EntrySecret,
}

/// Plaintext metadata only: safe to list and search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntrySummary {
    pub id: String,
    pub title: String,
    /// Unix time in milliseconds.
    pub created_at: i64,
    /// Unix time in milliseconds.
    pub updated_at: i64,
}

/// A fully decrypted entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    #[serde(flatten)]
    pub summary: EntrySummary,
    pub secret: EntrySecret,
}
