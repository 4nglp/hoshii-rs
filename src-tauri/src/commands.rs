//! The 12 Tauri commands: thin wrappers over `hoshii-core` and the session.
//! The capability file grants the webview exactly these, and nothing else.

use std::sync::Arc;
use std::time::{Duration, Instant};

use hoshii_core::vault::MIN_PASSWORD_CHARS;
use hoshii_core::{
    Entry, EntryInput, EntrySummary, Error, ExposeSecret, GeneratorOptions, KdfParams, SecretString, Vault,
};
use serde::{Deserialize, Serialize};
use tauri::State;
use zeroize::Zeroizing;

use crate::error::{CmdError, CmdResult};
use crate::state::{AppState, Status};

pub type Shared = Arc<AppState>;

/// Target duration for one Argon2id derivation on this machine.
const KDF_TARGET: Duration = Duration::from_millis(500);

/// Run slow work (Argon2id) off the async runtime so the UI stays responsive.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> hoshii_core::Result<T> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| CmdError::internal())?
        .map_err(Into::into)
}

// ---------------------------------------------------------------- vault ----

#[tauri::command]
pub async fn create_vault(state: State<'_, Shared>, password: String) -> CmdResult<Status> {
    let password = SecretString::from(password);
    if password.expose_secret().chars().count() < MIN_PASSWORD_CHARS {
        return Err(Error::InvalidInput("master password must be at least 8 characters").into());
    }
    let st = state.inner().clone();
    if Vault::exists(&st.vault_path) {
        return Err(Error::VaultExists.into());
    }
    let path = st.vault_path.clone();
    let vault = blocking(move || {
        let params = KdfParams::calibrate(KDF_TARGET)?;
        Vault::create(&path, &password, params)
    })
    .await?;
    st.session().set_unlocked(vault);
    Ok(st.status())
}

#[tauri::command]
pub async fn unlock(state: State<'_, Shared>, password: String) -> CmdResult<Status> {
    let password = SecretString::from(password);
    let st = state.inner().clone();
    let path = st.vault_path.clone();
    let vault = blocking(move || Vault::unlock(&path, &password)).await?;
    st.session().set_unlocked(vault);
    Ok(st.status())
}

#[tauri::command]
pub fn lock(state: State<'_, Shared>) -> Status {
    state.lock_all();
    state.status()
}

/// Polled by the UI. `touch: true` means the user interacted with the window
/// since the last poll, which resets the idle timer. Polling alone does not.
#[tauri::command]
pub fn status(state: State<'_, Shared>, touch: Option<bool>) -> Status {
    if touch.unwrap_or(false) {
        state.session().touch();
    }
    state.status()
}

// -------------------------------------------------------------- entries ----

#[tauri::command]
pub fn list_entries(state: State<'_, Shared>) -> CmdResult<Vec<EntrySummary>> {
    Ok(state.session().vault()?.list()?)
}

#[tauri::command]
pub fn search(state: State<'_, Shared>, query: String) -> CmdResult<Vec<EntrySummary>> {
    Ok(state.session().vault()?.search(&query)?)
}

#[tauri::command]
pub fn get_entry(state: State<'_, Shared>, id: String) -> CmdResult<Entry> {
    Ok(state.session().vault()?.get(&id)?)
}

#[tauri::command]
pub fn create_entry(state: State<'_, Shared>, input: EntryInput) -> CmdResult<EntrySummary> {
    Ok(state.session().vault()?.create_entry(&input)?)
}

#[tauri::command]
pub fn update_entry(state: State<'_, Shared>, id: String, input: EntryInput) -> CmdResult<EntrySummary> {
    Ok(state.session().vault()?.update_entry(&id, &input)?)
}

#[tauri::command]
pub fn delete_entry(state: State<'_, Shared>, id: String) -> CmdResult<()> {
    Ok(state.session().vault()?.delete_entry(&id)?)
}

// ---------------------------------------------------------------- tools ----

#[tauri::command]
pub fn generate_password(state: State<'_, Shared>, options: GeneratorOptions) -> CmdResult<String> {
    state.session().touch();
    let mut pw = hoshii_core::generate_password(&options)?;
    Ok(std::mem::take(&mut *pw))
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SecretField {
    Username,
    Password,
    Url,
    Notes,
}

/// What to copy. Entry fields are read in Rust, so a stored password never has
/// to travel to the webview just to be copied.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum CopySource {
    Entry { id: String, field: SecretField },
    Text { value: String },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyResult {
    pub clear_in_ms: u64,
}

#[tauri::command]
pub fn copy_secret(state: State<'_, Shared>, source: CopySource) -> CmdResult<CopyResult> {
    let mut session = state.session();
    let value = match source {
        CopySource::Entry { id, field } => {
            let mut entry = session.vault()?.get(&id)?;
            let s = &mut entry.secret;
            Zeroizing::new(std::mem::take(match field {
                SecretField::Username => &mut s.username,
                SecretField::Password => &mut s.password,
                SecretField::Url => &mut s.url,
                SecretField::Notes => &mut s.notes,
            }))
        }
        CopySource::Text { value } => {
            session.touch();
            Zeroizing::new(value)
        }
    };
    let clear_in = state.clipboard().copy(value, Instant::now())?;
    Ok(CopyResult { clear_in_ms: clear_in.as_millis() as u64 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_source_wire_format() {
        let s: CopySource = serde_json::from_str(r#"{"kind":"entry","id":"x","field":"password"}"#).unwrap();
        assert!(matches!(s, CopySource::Entry { field: SecretField::Password, .. }));
        let s: CopySource = serde_json::from_str(r#"{"kind":"text","value":"abc"}"#).unwrap();
        assert!(matches!(s, CopySource::Text { .. }));
        assert!(serde_json::from_str::<CopySource>(r#"{"kind":"file","path":"C:/"}"#).is_err());
    }

    #[test]
    fn errors_never_leak_internal_details() {
        let storage = rusqlite_err();
        assert!(matches!(storage, Error::Storage(_)), "{storage:?}");
        let e: CmdError = storage.into();
        assert_eq!(e.code, "internal");
        assert!(!e.message.to_lowercase().contains("sql"));
        let e: CmdError = Error::WrongPassword.into();
        assert_eq!(e.code, "wrong_password");
    }

    fn rusqlite_err() -> hoshii_core::Error {
        // Build a real storage error without exposing rusqlite in this crate's deps.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("v.hoshii"), b"not a database").unwrap();
        Vault::unlock(&dir.path().join("v.hoshii"), &SecretString::from("whatever1".to_owned())).unwrap_err()
    }
}
