//! # hoshii-core
//!
//! The crypto and storage core of Hoshii (欲しい), a local-first password vault.
//!
//! This crate has **no UI and no network code**. The Tauri app (and, later, a
//! sync client) are thin layers on top of it.
//!
//! ## Scheme
//! * **KDF**: Argon2id with a random 16-byte salt. Parameters are calibrated once
//!   at vault creation and stored next to the salt.
//! * **AEAD**: XChaCha20-Poly1305, a fresh random 24-byte nonce for every
//!   encryption. Each entry's secret fields are serialised to JSON and encrypted
//!   as one blob. The entry id and title are bound in as associated data, so
//!   rows cannot be swapped or renamed on disk without detection.
//! * **Unlock check**: an encrypted known value (the *verifier*) lives in `meta`.
//!   Unlocking means the verifier decrypts. The password and any hash of it are
//!   never stored.

pub mod crypto;
pub mod error;
pub mod generator;
pub mod kdf;
pub mod model;
mod store;
pub mod vault;

pub use error::{Error, Result};
pub use generator::{GeneratorOptions, generate_password};
pub use kdf::KdfParams;
pub use model::{Entry, EntryInput, EntrySecret, EntrySummary};
pub use secrecy::{ExposeSecret, SecretString};
pub use vault::{SCHEMA_VERSION, Vault};
