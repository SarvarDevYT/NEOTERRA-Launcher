// NeoTerra Minecraft Launcher — Path Utilities
use std::path::{Path, PathBuf};
use std::fs;

pub fn get_default_game_dir() -> PathBuf {
    if let Some(appdata) = dirs::data_dir() {
        appdata.join(".neoterra")
    } else {
        PathBuf::from(".neoterra")
    }
}

pub fn get_assets_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("assets")
}

pub fn get_indexes_dir(game_dir: &Path) -> PathBuf {
    get_assets_dir(game_dir).join("indexes")
}

pub fn get_objects_dir(game_dir: &Path) -> PathBuf {
    get_assets_dir(game_dir).join("objects")
}

pub fn get_libraries_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("libraries")
}

pub fn get_versions_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("versions")
}

pub fn get_version_dir(game_dir: &Path, version_id: &str) -> PathBuf {
    get_versions_dir(game_dir).join(version_id)
}

pub fn get_version_jar(game_dir: &Path, version_id: &str) -> PathBuf {
    get_version_dir(game_dir, version_id).join(format!("{}.jar", version_id))
}

pub fn get_version_json(game_dir: &Path, version_id: &str) -> PathBuf {
    get_version_dir(game_dir, version_id).join(format!("{}.json", version_id))
}

pub fn get_runtime_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("runtime")
}

pub fn get_mods_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("mods")
}

pub fn get_instance_dir(game_dir: &Path, version: &str, loader: &str) -> PathBuf {
    let loader_clean = if loader.is_empty() || loader == "vanilla" {
        "vanilla"
    } else {
        loader
    };
    game_dir.join("instances").join(format!("{}-{}", version, loader_clean))
}

pub fn ensure_game_dirs(game_dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(game_dir)?;
    fs::create_dir_all(get_assets_dir(game_dir))?;
    fs::create_dir_all(get_indexes_dir(game_dir))?;
    fs::create_dir_all(get_objects_dir(game_dir))?;
    fs::create_dir_all(get_libraries_dir(game_dir))?;
    fs::create_dir_all(get_versions_dir(game_dir))?;
    fs::create_dir_all(get_runtime_dir(game_dir))?;
    fs::create_dir_all(get_mods_dir(game_dir))?;
    Ok(())
}
