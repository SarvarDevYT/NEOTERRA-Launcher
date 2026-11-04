// NeoTerra Minecraft Launcher — System Utilities & Native OS Integration
use serde::Serialize;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfo {
    pub platform: String,
    pub arch: String,
    pub game_dir: String,
    pub os_name: String,
}

pub fn get_system_info(game_dir: &Path) -> SystemInfo {
    SystemInfo {
        platform: "win32".to_string(),
        arch: if cfg!(target_arch = "x86_64") { "x64".to_string() } else { "x86".to_string() },
        game_dir: game_dir.to_string_lossy().to_string(),
        os_name: std::env::consts::OS.to_string(),
    }
}

pub fn open_path_in_explorer(path: &Path) -> Result<(), std::io::Error> {
    if !path.exists() {
        let _ = std::fs::create_dir_all(path);
    }
    Command::new("explorer").arg(path).spawn()?;
    Ok(())
}

pub fn open_external_url(url: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Validate protocol to prevent injection or malicious schemes
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Xavfsizlik sababli faqat HTTP/HTTPS havolalar ruxsat etilgan".into());
    }

    // Windows URL protocol handler without shell
    Command::new("rundll32")
        .arg("url.dll,FileProtocolHandler")
        .arg(url)
        .spawn()?;

    Ok(())
}

