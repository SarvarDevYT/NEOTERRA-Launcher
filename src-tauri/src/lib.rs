// NeoTerra Minecraft Launcher — Tauri Core Entrypoint
pub mod commands;
pub mod downloader;
pub mod java;
pub mod launcher;
pub mod manifest;
pub mod oauth;
pub mod paths;
pub mod system;

use commands::LauncherState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(LauncherState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_system_info,
            commands::get_mc_versions_list,
            commands::launch_game,
            commands::cancel_launch,
            commands::open_game_dir,
            commands::open_mods_dir,
            commands::open_external,
            commands::fetch_bytes,
            commands::check_java,
            commands::install_java,
            commands::oauth_begin,
            commands::oauth_await,
            commands::oauth_cancel,
            commands::window_minimize,
            commands::window_close,
            commands::window_toggle_maximize,
        ])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
