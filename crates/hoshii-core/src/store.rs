//! SQLite persistence. Knows nothing about keys: it stores opaque blobs.
//!
//! ```sql
//! meta(key TEXT PRIMARY KEY, value BLOB)
//! entries(id TEXT PRIMARY KEY, title TEXT, ciphertext BLOB, nonce BLOB,
//!         created_at INTEGER, updated_at INTEGER)
//! ```

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::{Error, Result};

pub(crate) mod keys {
    pub const SCHEMA_VERSION: &str = "schema_version";
    pub const KDF_PARAMS: &str = "kdf_params";
    pub const KDF_SALT: &str = "kdf_salt";
    pub const VERIFIER_CIPHERTEXT: &str = "verifier_ciphertext";
    pub const VERIFIER_NONCE: &str = "verifier_nonce";
}

/// One stored row of the `entries` table.
#[derive(Debug, Clone)]
pub(crate) struct EntryRow {
    pub id: String,
    pub title: String,
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
    pub created_at: i64,
    pub updated_at: i64,
}

pub(crate) struct Store {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS entries (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    ciphertext  BLOB NOT NULL,
    nonce       BLOB NOT NULL,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);
";

impl Store {
    fn configure(conn: &Connection) -> Result<()> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        // Overwrite deleted content instead of leaving it in free pages.
        conn.pragma_update(None, "secure_delete", "ON")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(())
    }

    /// Open an existing vault file. Fails with `VaultNotFound` if absent.
    pub fn open(path: &Path) -> Result<Store> {
        if !path.is_file() {
            return Err(Error::VaultNotFound);
        }
        let conn = Connection::open(path)?;
        Self::configure(&conn)?;
        Ok(Store { conn })
    }

    /// Create a new vault file (and parent folders) with an empty schema.
    pub fn create(path: &Path) -> Result<Store> {
        if path.exists() {
            return Err(Error::VaultExists);
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::configure(&conn)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Store { conn })
    }

    pub fn transaction<T>(&mut self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let tx = self.conn.transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }

    pub fn set_meta(conn: &Connection, key: &str, value: &[u8]) -> Result<()> {
        conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_meta(&self, key: &str) -> Result<Vec<u8>> {
        self.conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?
            .ok_or(Error::CorruptMeta)
    }

    pub fn list_entries(&self) -> Result<Vec<EntryRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, ciphertext, nonce, created_at, updated_at
             FROM entries ORDER BY title COLLATE NOCASE, created_at",
        )?;
        let rows = stmt.query_map([], row_to_entry)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_entry(&self, id: &str) -> Result<EntryRow> {
        self.conn
            .query_row(
                "SELECT id, title, ciphertext, nonce, created_at, updated_at
                 FROM entries WHERE id = ?1",
                [id],
                row_to_entry,
            )
            .optional()?
            .ok_or(Error::EntryNotFound)
    }

    pub fn insert_entry(&self, row: &EntryRow) -> Result<()> {
        self.conn.execute(
            "INSERT INTO entries (id, title, ciphertext, nonce, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![row.id, row.title, row.ciphertext, row.nonce, row.created_at, row.updated_at],
        )?;
        Ok(())
    }

    pub fn update_entry(&self, row: &EntryRow) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE entries SET title = ?2, ciphertext = ?3, nonce = ?4, updated_at = ?5
             WHERE id = ?1",
            params![row.id, row.title, row.ciphertext, row.nonce, row.updated_at],
        )?;
        if n == 0 { Err(Error::EntryNotFound) } else { Ok(()) }
    }

    pub fn delete_entry(&self, id: &str) -> Result<()> {
        let n = self.conn.execute("DELETE FROM entries WHERE id = ?1", [id])?;
        if n == 0 { Err(Error::EntryNotFound) } else { Ok(()) }
    }

    /// Raw access for tests that simulate an attacker editing the file.
    #[cfg(test)]
    pub fn conn(&self) -> &Connection {
        &self.conn
    }
}

fn row_to_entry(r: &rusqlite::Row<'_>) -> rusqlite::Result<EntryRow> {
    Ok(EntryRow {
        id: r.get(0)?,
        title: r.get(1)?,
        ciphertext: r.get(2)?,
        nonce: r.get(3)?,
        created_at: r.get(4)?,
        updated_at: r.get(5)?,
    })
}
