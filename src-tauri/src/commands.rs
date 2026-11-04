// NeoTerra Minecraft Launcher — Tauri IPC Commands
use tauri::{AppHandle, Emitter, State, Window};
use std::path::PathBuf;
use std::sync::RwLock;

#[derive(Debug, Clone, serde::Serialize)]
pub struct IpcResult<T> {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl<T> IpcResult<T> {
    pub fn success(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn fail(err: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(err.into()),
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SystemInfoData {
    #[serde(rename = "totalRamGb")]
    pub total_ram_gb: u32,
    #[serde(rename = "recommendedRamGb")]
    pub recommended_ram_gb: u32,
    pub platform: String,
    #[serde(rename = "javaVersion")]
    pub java_version: Option<String>,
    #[serde(rename = "gameDir")]
    pub game_dir: String,
    #[serde(rename = "appVersion")]
    pub app_version: String,
}

pub struct LauncherState {
    pub engine: crate::launcher::LauncherEngine,
    pub game_dir: RwLock<PathBuf>,
    pub oauth: crate::oauth::OAuthServer,
}

impl LauncherState {
    pub fn new() -> Self {
        Self {
            engine: crate::launcher::LauncherEngine::new(),
            game_dir: RwLock::new(crate::paths::get_default_game_dir()),
            oauth: crate::oauth::OAuthServer::new(),
        }
    }
}

#[tauri::command]
pub fn get_system_info(state: State<LauncherState>) -> IpcResult<SystemInfoData> {
    let game_dir = match state.game_dir.read() {
        Ok(g) => g.clone(),
        Err(e) => return IpcResult::fail(e.to_string()),
    };

    let detected_java = crate::java::find_java_for_version(&game_dir, 21)
        .or_else(|| crate::java::find_java_for_version(&game_dir, 17))
        .or_else(|| crate::java::find_java_for_version(&game_dir, 8))
        .and_then(|p| crate::java::probe_java_binary(&p))
        .map(|info| format!("Java {} ({})", info.major_version, info.vendor));

    IpcResult::success(SystemInfoData {
        total_ram_gb: 16,
        recommended_ram_gb: 4,
        platform: "win32".to_string(),
        java_version: detected_java,
        game_dir: game_dir.to_string_lossy().to_string(),
        app_version: "1.6.2".to_string(),
    })
}

#[tauri::command]
pub async fn get_mc_versions_list(state: State<'_, LauncherState>) -> Result<IpcResult<Vec<crate::manifest::McVersionEntry>>, String> {
    let client = reqwest::Client::new();
    let game_dir = match state.game_dir.read() {
        Ok(g) => g.clone(),
        Err(e) => return Ok(IpcResult::fail(e.to_string())),
    };

    match crate::manifest::list_version_entries(&client, &game_dir).await {
        Ok(entries) => Ok(IpcResult::success(entries)),
        Err(e) => Ok(IpcResult::fail(e.to_string())),
    }
}

#[tauri::command]
pub async fn launch_game(
    app: AppHandle,
    state: State<'_, LauncherState>,
    req: crate::launcher::LaunchRequest,
) -> Result<IpcResult<()>, String> {
    let game_dir = match state.game_dir.read() {
        Ok(g) => g.clone(),
        Err(e) => return Ok(IpcResult::fail(e.to_string())),
    };

    let app_handle = app.clone();
    match state
        .engine
        .launch(req, &game_dir, move |evt| {
            let _ = app_handle.emit("launcher:event", evt);
        })
        .await
    {
        Ok(_) => Ok(IpcResult::success(())),
        Err(e) => Ok(IpcResult::fail(e.to_string())),
    }
}

#[tauri::command]
pub fn cancel_launch(state: State<LauncherState>) -> IpcResult<()> {
    state.engine.cancel();
    IpcResult::success(())
}

#[tauri::command]
pub fn open_game_dir(state: State<LauncherState>) -> IpcResult<()> {
    let game_dir = match state.game_dir.read() {
        Ok(g) => g.clone(),
        Err(e) => return IpcResult::fail(e.to_string()),
    };
    match crate::system::open_path_in_explorer(&game_dir) {
        Ok(_) => IpcResult::success(()),
        Err(e) => IpcResult::fail(e.to_string()),
    }
}

#[tauri::command]
pub fn open_mods_dir(state: State<LauncherState>) -> IpcResult<()> {
    let game_dir = match state.game_dir.read() {
        Ok(g) => g.clone(),
        Err(e) => return IpcResult::fail(e.to_string()),
    };
    let mods_dir = crate::paths::get_mods_dir(&game_dir);
    match crate::system::open_path_in_explorer(&mods_dir) {
        Ok(_) => IpcResult::success(()),
        Err(e) => IpcResult::fail(e.to_string()),
    }
}

#[tauri::command]
pub fn open_external(url: String) -> IpcResult<()> {
    match crate::system::open_external_url(&url) {
        Ok(_) => IpcResult::success(()),
        Err(e) => IpcResult::fail(e.to_string()),
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FetchBytesData {
    pub bytes: Vec<u8>,
    #[serde(rename = "contentType")]
    pub content_type: Option<String>,
}

#[tauri::command]
pub async fn fetch_bytes(url: String) -> Result<IpcResult<FetchBytesData>, String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Ok(IpcResult::fail("Xavfsizlik sababli faqat HTTP/HTTPS ruxsat etiladi"));
    }
    let client = reqwest::Client::new();
    let resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(e) => return Ok(IpcResult::fail(e.to_string())),
    };

    let content_type = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    match resp.bytes().await {
        Ok(bytes) => Ok(IpcResult::success(FetchBytesData {
            bytes: bytes.to_vec(),
            content_type,
        })),
        Err(e) => Ok(IpcResult::fail(e.to_string())),
    }
}

#[tauri::command]
pub async fn oauth_begin(
    state: State<'_, LauncherState>,
    page: Option<crate::oauth::OAuthPageStrings>,
) -> Result<IpcResult<()>, String> {
    match state.oauth.begin(page).await {
        Ok(_) => Ok(IpcResult::success(())),
        Err(e) => Ok(IpcResult::fail(e)),
    }
}

#[tauri::command]
pub async fn oauth_await(state: State<'_, LauncherState>) -> Result<IpcResult<String>, String> {
    match state.oauth.await_callback().await {
        Ok(code) => Ok(IpcResult::success(code)),
        Err(e) => Ok(IpcResult::fail(e)),
    }
}

#[tauri::command]
pub async fn oauth_cancel(state: State<'_, LauncherState>) -> Result<IpcResult<()>, String> {
    state.oauth.cancel().await;
    Ok(IpcResult::success(()))
}

#[tauri::command]
pub fn check_java(state: State<LauncherState>, version_id: String) -> IpcResult<Option<crate::java::JavaInfo>> {
    let game_dir = match state.game_dir.read() {
        Ok(g) => g.clone(),
        Err(e) => return IpcResult::fail(e.to_string()),
    };
    let required = crate::java::get_required_java_version(&version_id, None);
    if let Some(path) = crate::java::find_java_for_version(&game_dir, required) {
        IpcResult::success(crate::java::probe_java_binary(&path))
    } else {
        IpcResult::success(None)
    }
}

#[tauri::command]
pub async fn install_java(
    app: AppHandle,
    state: State<'_, LauncherState>,
    major_version: u32,
) -> Result<IpcResult<String>, String> {
    let client = reqwest::Client::new();
    let game_dir = match state.game_dir.read() {
        Ok(g) => g.clone(),
        Err(e) => return Ok(IpcResult::fail(e.to_string())),
    };

    let app_handle = app.clone();
    match crate::java::install_adoptium_jre(&client, &game_dir, major_version, move |p| {
        let _ = app_handle.emit("java:install-progress", p);
    })
    .await
    {
        Ok(path) => Ok(IpcResult::success(path.to_string_lossy().to_string())),
        Err(e) => Ok(IpcResult::fail(e.to_string())),
    }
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
