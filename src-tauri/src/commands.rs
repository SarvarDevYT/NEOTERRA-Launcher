// NeoTerra Minecraft Launcher — Tauri IPC Commands
use tauri::{AppHandle, Emitter, State, Window};
use std::path::PathBuf;
use std::sync::RwLock;

pub struct LauncherState {
    pub engine: crate::launcher::LauncherEngine,
    pub game_dir: RwLock<PathBuf>,
}

impl LauncherState {
    pub fn new() -> Self {
        Self {
            engine: crate::launcher::LauncherEngine::new(),
            game_dir: RwLock::new(crate::paths::get_default_game_dir()),
        }
    }
}

#[tauri::command]
pub fn get_system_info(state: State<LauncherState>) -> Result<crate::system::SystemInfo, String> {
    let game_dir = state.game_dir.read().map_err(|e| e.to_string())?;
    Ok(crate::system::get_system_info(&game_dir))
}

#[tauri::command]
pub async fn get_mc_versions(state: State<'_, LauncherState>) -> Result<crate::manifest::VersionManifest, String> {
    let client = reqwest::Client::new();
    let game_dir = {
        let guard = state.game_dir.read().map_err(|e| e.to_string())?;
        guard.clone()
    };

    crate::manifest::fetch_version_manifest(&client, &game_dir)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn launch_game(
    app: AppHandle,
    state: State<'_, LauncherState>,
    req: crate::launcher::LaunchRequest,
) -> Result<(), String> {
    let game_dir = {
        let guard = state.game_dir.read().map_err(|e| e.to_string())?;
        guard.clone()
    };

    let app_handle = app.clone();
    state
        .engine
        .launch(req, &game_dir, move |evt| {
            let _ = app_handle.emit("launcher:event", evt);
        })
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cancel_launch(state: State<LauncherState>) -> Result<(), String> {
    state.engine.cancel();
    Ok(())
}

#[tauri::command]
pub fn open_game_dir(state: State<LauncherState>) -> Result<(), String> {
    let game_dir = state.game_dir.read().map_err(|e| e.to_string())?;
    crate::system::open_path_in_explorer(&game_dir).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_mods_dir(state: State<LauncherState>) -> Result<(), String> {
    let game_dir = state.game_dir.read().map_err(|e| e.to_string())?;
    let mods_dir = crate::paths::get_mods_dir(&game_dir);
    crate::system::open_path_in_explorer(&mods_dir).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_external(url: String) -> Result<(), String> {
    crate::system::open_external_url(&url).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn fetch_bytes(url: String) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Xavfsizlik sababli faqat HTTP/HTTPS ruxsat etiladi".to_string());
    }
    let client = reqwest::Client::new();
    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    Ok(bytes.to_vec())
}

#[tauri::command]
pub fn check_java(state: State<LauncherState>, version_id: String) -> Result<Option<crate::java::JavaInfo>, String> {
    let game_dir = state.game_dir.read().map_err(|e| e.to_string())?;
    let required = crate::java::get_required_java_version(&version_id, None);
    if let Some(path) = crate::java::find_java_for_version(&game_dir, required) {
        Ok(crate::java::probe_java_binary(&path))
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub async fn install_java(
    app: AppHandle,
    state: State<'_, LauncherState>,
    major_version: u32,
) -> Result<String, String> {
    let client = reqwest::Client::new();
    let game_dir = {
        let guard = state.game_dir.read().map_err(|e| e.to_string())?;
        guard.clone()
    };

    let app_handle = app.clone();
    let path = crate::java::install_adoptium_jre(&client, &game_dir, major_version, move |p| {
        let _ = app_handle.emit("java:install-progress", p);
    })
    .await
    .map_err(|e| e.to_string())?;

    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn window_minimize(window: Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn window_close(window: Window) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn window_toggle_maximize(window: Window) -> Result<(), String> {
    let is_max = window.is_maximized().map_err(|e| e.to_string())?;
    if is_max {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}
