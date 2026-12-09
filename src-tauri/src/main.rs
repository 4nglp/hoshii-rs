// No console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod commands;
mod error;
mod session;
mod settings;
mod state;

use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{Manager, RunEvent};

use crate::commands::Shared;
use crate::settings::Settings;
use crate::state::AppState;

const TICK: Duration = Duration::from_millis(500);

fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let mut data_dir = app.path().app_data_dir()?;
            let mut config_dir = app.path().app_config_dir()?;
            // Debug builds only: point the app at a scratch folder for testing.
            #[cfg(debug_assertions)]
            if let Some(dir) = std::env::var_os("HOSHII_DEV_DATA_DIR") {
                data_dir = dir.into();
                config_dir = data_dir.clone();
            }
            let settings = Settings::load_or_init(&config_dir);
            let state: Shared = Arc::new(AppState::new(data_dir.join("vault.hoshii"), settings));

            // Heartbeat for auto-lock and clipboard clearing. Runs in Rust, so
            // it works even if the webview is frozen or its timers throttled.
            let ticker = state.clone();
            std::thread::Builder::new().name("hoshii-heartbeat".into()).spawn(move || {
                loop {
                    std::thread::sleep(TICK);
                    ticker.tick(Instant::now());
                }
            })?;

            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::create_vault,
            commands::unlock,
            commands::lock,
            commands::status,
            commands::list_entries,
            commands::get_entry,
            commands::create_entry,
            commands::update_entry,
            commands::delete_entry,
            commands::search,
            commands::generate_password,
            commands::copy_secret,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Hoshii");

    app.run(|handle, event| {
        if let RunEvent::Exit = event
            && let Some(state) = handle.try_state::<Shared>()
        {
            state.lock_all();
        }
    });
}
