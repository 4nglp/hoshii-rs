// Declaring the app's commands here makes tauri-build generate one
// `allow-<command>` permission per command. A command not granted in
// `capabilities/main.json` cannot be invoked from the webview at all.
const COMMANDS: &[&str] = &[
    "create_vault",
    "unlock",
    "lock",
    "status",
    "list_entries",
    "get_entry",
    "create_entry",
    "update_entry",
    "delete_entry",
    "search",
    "generate_password",
    "copy_secret",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
