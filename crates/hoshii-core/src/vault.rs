//! The unlocked vault: the only type that holds the key.
//!
//! A [`Vault`] value *is* an unlocked session. Locking means dropping it, which
//! zeroes the key (it lives in a `SecretBox`).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroizing;

use crate::crypto::{self, NONCE_LEN};
use crate::error::{Error, Result};
use crate::kdf::{self, KdfParams, MasterKey, SALT_LEN};
use crate::model::{Entry, EntryInput, EntrySecret, EntrySummary};
use crate::store::{EntryRow, Store, keys};

/// On-disk format version, stored in `meta.schema_version`.
pub const SCHEMA_VERSION: i64 = 1;

/// Minimum master password length, in characters.
pub const MIN_PASSWORD_CHARS: usize = 8;
const MAX_TITLE_CHARS: usize = 200;

const VERIFIER_PLAINTEXT: &[u8] = b"hoshii-verifier-v1";
const VERIFIER_AAD: &[u8] = b"hoshii/verifier/v1";

pub struct Vault {
    store: Store,
    key: MasterKey,
    path: PathBuf,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault").field("path", &self.path).finish_non_exhaustive()
    }
}

/// Associated data for an entry: binds the ciphertext to its row id and title,
/// so an attacker with file access can't swap blobs between rows or rename one.
fn entry_aad(id: &str, title: &str) -> Vec<u8> {
    format!("hoshii/entry/v1\0{id}\0{title}").into_bytes()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

fn clean_title(title: &str) -> Result<String> {
    let t = title.trim();
    if t.is_empty() {
        return Err(Error::InvalidInput("title cannot be empty"));
    }
    if t.chars().count() > MAX_TITLE_CHARS {
        return Err(Error::InvalidInput("title is too long"));
    }
    Ok(t.to_owned())
}

impl Vault {
    /// Whether a vault file exists at `path`.
    pub fn exists(path: &Path) -> bool {
        path.is_file()
    }

    /// Create a new vault at `path` and return it unlocked.
    ///
    /// Use [`KdfParams::calibrate`] for real vaults.
    pub fn create(path: &Path, password: &SecretString, params: KdfParams) -> Result<Vault> {
        if password.expose_secret().chars().count() < MIN_PASSWORD_CHARS {
            return Err(Error::InvalidInput("master password must be at least 8 characters"));
        }
        if path.exists() {
            return Err(Error::VaultExists);
        }

        let salt = kdf::random_salt();
        let key = kdf::derive_key(password.expose_secret().as_bytes(), &salt, &params)?;
        let verifier = crypto::encrypt(&key, VERIFIER_PLAINTEXT, VERIFIER_AAD)?;
        let params_json = serde_json::to_vec(&params)?;

        let result = Store::create(path).and_then(|mut store| {
            store.transaction(|tx| {
                Store::set_meta(tx, keys::SCHEMA_VERSION, &SCHEMA_VERSION.to_le_bytes())?;
                Store::set_meta(tx, keys::KDF_PARAMS, &params_json)?;
                Store::set_meta(tx, keys::KDF_SALT, &salt)?;
                Store::set_meta(tx, keys::VERIFIER_CIPHERTEXT, &verifier.ciphertext)?;
                Store::set_meta(tx, keys::VERIFIER_NONCE, &verifier.nonce)?;
                Ok(())
            })?;
            Ok(store)
        });

        match result {
            Ok(store) => Ok(Vault { store, key, path: path.to_owned() }),
            Err(e) => {
                // Don't leave a half-written vault behind.
                if !matches!(e, Error::VaultExists) {
                    remove_vault_files(path);
                }
                Err(e)
            }
        }
    }

    /// Open the vault at `path` and unlock it with `password`.
    pub fn unlock(path: &Path, password: &SecretString) -> Result<Vault> {
        let store = Store::open(path)?;

        let version_bytes: [u8; 8] = store
            .get_meta(keys::SCHEMA_VERSION)?
            .try_into()
            .map_err(|_| Error::CorruptMeta)?;
        let version = i64::from_le_bytes(version_bytes);
        if version != SCHEMA_VERSION {
            return Err(Error::UnsupportedSchema(version));
        }

        let params: KdfParams =
            serde_json::from_slice(&store.get_meta(keys::KDF_PARAMS)?).map_err(|_| Error::CorruptMeta)?;
        let salt: [u8; SALT_LEN] = store
            .get_meta(keys::KDF_SALT)?
            .try_into()
            .map_err(|_| Error::CorruptMeta)?;
        let verifier_ct = store.get_meta(keys::VERIFIER_CIPHERTEXT)?;
        let verifier_nonce = store.get_meta(keys::VERIFIER_NONCE)?;
        if verifier_nonce.len() != NONCE_LEN {
            return Err(Error::CorruptMeta);
        }

        let key = kdf::derive_key(password.expose_secret().as_bytes(), &salt, &params)?;
        // A tampered verifier and a wrong password are indistinguishable by
        // design; both are reported as a wrong password.
        let plain = crypto::decrypt(&key, &verifier_ct, &verifier_nonce, VERIFIER_AAD)
            .map_err(|_| Error::WrongPassword)?;
        if plain.as_slice() != VERIFIER_PLAINTEXT {
            return Err(Error::WrongPassword);
        }

        Ok(Vault { store, key, path: path.to_owned() })
    }

    /// Lock the vault. Equivalent to dropping it; the key is zeroed.
    pub fn lock(self) {}

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// All entries, titles only (nothing is decrypted).
    pub fn list(&self) -> Result<Vec<EntrySummary>> {
        Ok(self.store.list_entries()?.into_iter().map(summary).collect())
    }

    /// Case-insensitive substring search over titles. Empty query lists all.
    pub fn search(&self, query: &str) -> Result<Vec<EntrySummary>> {
        let q = query.trim().to_lowercase();
        let all = self.list()?;
        if q.is_empty() {
            return Ok(all);
        }
        Ok(all.into_iter().filter(|e| e.title.to_lowercase().contains(&q)).collect())
    }

    /// Decrypt one entry.
    pub fn get(&self, id: &str) -> Result<Entry> {
        let row = self.store.get_entry(id)?;
        let plain = crypto::decrypt(&self.key, &row.ciphertext, &row.nonce, &entry_aad(&row.id, &row.title))?;
        let secret: EntrySecret = serde_json::from_slice(&plain).map_err(|_| Error::Tampered)?;
        Ok(Entry { summary: summary(row), secret })
    }

    pub fn create_entry(&self, input: &EntryInput) -> Result<EntrySummary> {
        let title = clean_title(&input.title)?;
        let id = uuid::Uuid::new_v4().to_string();
        let sealed = self.seal(&id, &title, &input.secret)?;
        let now = now_ms();
        let row = EntryRow {
            id,
            title,
            ciphertext: sealed.ciphertext,
            nonce: sealed.nonce.to_vec(),
            created_at: now,
            updated_at: now,
        };
        self.store.insert_entry(&row)?;
        Ok(summary(row))
    }

    /// Replace an entry's title and secret. Always re-encrypts with a new nonce.
    pub fn update_entry(&self, id: &str, input: &EntryInput) -> Result<EntrySummary> {
        let existing = self.store.get_entry(id)?;
        let title = clean_title(&input.title)?;
        let sealed = self.seal(id, &title, &input.secret)?;
        let row = EntryRow {
            id: existing.id,
            title,
            ciphertext: sealed.ciphertext,
            nonce: sealed.nonce.to_vec(),
            created_at: existing.created_at,
            updated_at: now_ms().max(existing.updated_at),
        };
        self.store.update_entry(&row)?;
        Ok(summary(row))
    }

    pub fn delete_entry(&self, id: &str) -> Result<()> {
        self.store.delete_entry(id)
    }

    fn seal(&self, id: &str, title: &str, secret: &EntrySecret) -> Result<crypto::Sealed> {
        let json = Zeroizing::new(serde_json::to_vec(secret)?);
        crypto::encrypt(&self.key, &json, &entry_aad(id, title))
    }
}

fn summary(row: EntryRow) -> EntrySummary {
    EntrySummary {
        id: row.id,
        title: row.title,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn remove_vault_files(path: &Path) {
    let _ = std::fs::remove_file(path);
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(p));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use tempfile::TempDir;

    const P: KdfParams = KdfParams::INSECURE_FOR_TESTS;

    fn pw(s: &str) -> SecretString {
        SecretString::from(s.to_owned())
    }

    fn new_vault() -> (TempDir, PathBuf, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("vault.hoshii");
        let v = Vault::create(&path, &pw("correct horse"), P).unwrap();
        (dir, path, v)
    }

    fn sample(title: &str) -> EntryInput {
        EntryInput {
            title: title.into(),
            secret: EntrySecret {
                username: "reimi@example.com".into(),
                password: "p@ss-欲しい-123".into(),
                url: "https://example.com".into(),
                notes: "line 1\nline 2".into(),
            },
        }
    }

    #[test]
    fn entry_round_trip_survives_reopen() {
        let (_d, path, v) = new_vault();
        let input = sample("GitHub");
        let s = v.create_entry(&input).unwrap();
        v.lock();

        let v = Vault::unlock(&path, &pw("correct horse")).unwrap();
        let e = v.get(&s.id).unwrap();
        assert_eq!(e.summary.title, "GitHub");
        assert_eq!(e.secret, input.secret);
    }

    #[test]
    fn secrets_are_not_stored_in_plaintext() {
        let (_d, path, v) = new_vault();
        v.create_entry(&sample("GitHub")).unwrap();
        drop(v);
        let bytes = std::fs::read(&path).unwrap();
        let wal = std::fs::read(format!("{}-wal", path.display())).unwrap_or_default();
        for hay in [&bytes, &wal] {
            assert!(!hay.windows(b"reimi@example.com".len()).any(|w| w == b"reimi@example.com"));
            assert!(!hay.windows(b"correct horse".len()).any(|w| w == b"correct horse"));
        }
    }

    #[test]
    fn wrong_password_is_rejected() {
        let (_d, path, v) = new_vault();
        drop(v);
        let err = Vault::unlock(&path, &pw("correct horsf")).unwrap_err();
        assert!(matches!(err, Error::WrongPassword));
        assert!(Vault::unlock(&path, &pw("correct horse")).is_ok());
    }

    #[test]
    fn short_password_and_existing_vault_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.hoshii");
        assert!(matches!(Vault::create(&path, &pw("short"), P), Err(Error::InvalidInput(_))));
        assert!(!path.exists());
        Vault::create(&path, &pw("long enough"), P).unwrap();
        assert!(matches!(Vault::create(&path, &pw("long enough"), P), Err(Error::VaultExists)));
    }

    #[test]
    fn missing_vault_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let err = Vault::unlock(&dir.path().join("nope.hoshii"), &pw("whatever1")).unwrap_err();
        assert!(matches!(err, Error::VaultNotFound));
    }

    #[test]
    fn tampered_ciphertext_is_rejected() {
        let (_d, _p, v) = new_vault();
        let s = v.create_entry(&sample("GitHub")).unwrap();
        let mut ct: Vec<u8> = v
            .store
            .conn()
            .query_row("SELECT ciphertext FROM entries WHERE id = ?1", [&s.id], |r| r.get(0))
            .unwrap();
        ct[3] ^= 0xff;
        v.store
            .conn()
            .execute("UPDATE entries SET ciphertext = ?1 WHERE id = ?2", rusqlite::params![ct, s.id])
            .unwrap();
        assert!(matches!(v.get(&s.id), Err(Error::Tampered)));
    }

    #[test]
    fn renamed_title_is_detected() {
        let (_d, _p, v) = new_vault();
        let s = v.create_entry(&sample("GitHub")).unwrap();
        v.store
            .conn()
            .execute("UPDATE entries SET title = 'Bank' WHERE id = ?1", [&s.id])
            .unwrap();
        assert!(matches!(v.get(&s.id), Err(Error::Tampered)));
    }

    #[test]
    fn swapped_rows_are_detected() {
        let (_d, _p, v) = new_vault();
        let a = v.create_entry(&sample("A")).unwrap();
        let b = v.create_entry(&sample("B")).unwrap();
        // Give row A the ciphertext and nonce of row B.
        v.store
            .conn()
            .execute(
                "UPDATE entries SET (ciphertext, nonce) =
                   (SELECT ciphertext, nonce FROM entries WHERE id = ?2) WHERE id = ?1",
                [&a.id, &b.id],
            )
            .unwrap();
        assert!(matches!(v.get(&a.id), Err(Error::Tampered)));
    }

    #[test]
    fn tampered_kdf_params_do_not_unlock() {
        let (_d, path, v) = new_vault();
        let weaker = serde_json::to_vec(&KdfParams { m_cost_kib: 16, ..P }).unwrap();
        Store::set_meta(v.store.conn(), keys::KDF_PARAMS, &weaker).unwrap();
        drop(v);
        assert!(matches!(Vault::unlock(&path, &pw("correct horse")), Err(Error::WrongPassword)));
    }

    #[test]
    fn future_schema_is_refused() {
        let (_d, path, v) = new_vault();
        Store::set_meta(v.store.conn(), keys::SCHEMA_VERSION, &2i64.to_le_bytes()).unwrap();
        drop(v);
        assert!(matches!(
            Vault::unlock(&path, &pw("correct horse")),
            Err(Error::UnsupportedSchema(2))
        ));
    }

    #[test]
    fn nonces_are_unique_across_entries_and_updates() {
        let (_d, _p, v) = new_vault();
        let mut ids = Vec::new();
        for i in 0..50 {
            ids.push(v.create_entry(&sample(&format!("entry {i}"))).unwrap().id);
        }
        for id in &ids {
            v.update_entry(id, &sample("updated")).unwrap();
        }
        let nonces: Vec<Vec<u8>> = v
            .store
            .conn()
            .prepare("SELECT nonce FROM entries")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let mut all: HashSet<Vec<u8>> = nonces.into_iter().collect();
        all.insert(v.store.get_meta(keys::VERIFIER_NONCE).unwrap());
        assert_eq!(all.len(), 51);
    }

    #[test]
    fn update_delete_and_search() {
        let (_d, _p, v) = new_vault();
        let gh = v.create_entry(&sample("GitHub")).unwrap();
        v.create_entry(&sample("Gmail")).unwrap();
        v.create_entry(&sample("Bank of Morocco")).unwrap();

        assert_eq!(v.search("g").unwrap().len(), 2);
        assert_eq!(v.search("  MOROCCO ").unwrap().len(), 1);
        assert_eq!(v.search("").unwrap().len(), 3);

        let mut changed = sample("GitLab");
        changed.secret.password = "new password".into();
        let s = v.update_entry(&gh.id, &changed).unwrap();
        assert_eq!(s.created_at, gh.created_at);
        let e = v.get(&gh.id).unwrap();
        assert_eq!(e.summary.title, "GitLab");
        assert_eq!(e.secret.password, "new password");

        v.delete_entry(&gh.id).unwrap();
        assert!(matches!(v.get(&gh.id), Err(Error::EntryNotFound)));
        assert!(matches!(v.delete_entry(&gh.id), Err(Error::EntryNotFound)));
        assert_eq!(v.list().unwrap().len(), 2);
    }

    #[test]
    fn empty_title_is_rejected() {
        let (_d, _p, v) = new_vault();
        assert!(matches!(v.create_entry(&sample("   ")), Err(Error::InvalidInput(_))));
    }
}
