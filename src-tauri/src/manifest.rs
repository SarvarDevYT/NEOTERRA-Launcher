// NeoTerra Minecraft Launcher — Version Manifest & Metadata Engine
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MOJANG_MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const MINECRAFT_RESOURCES_BASE: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub release_type: String,
    pub url: String,
    pub time: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
    pub sha1: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDetail {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    pub arguments: Option<VersionArguments>,
    #[serde(rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    #[serde(rename = "assetIndex")]
    pub asset_index: Option<AssetIndexRef>,
    pub downloads: Option<VersionDownloads>,
    pub libraries: Vec<VersionLibrary>,
    #[serde(rename = "javaVersion")]
    pub java_version: Option<JavaVersionRequirement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JavaVersionRequirement {
    pub component: String,
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionArguments {
    pub game: Option<Vec<serde_json::Value>>,
    pub jvm: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    #[serde(rename = "totalSize")]
    pub total_size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDownloads {
    pub client: Option<DownloadFileRef>,
    pub server: Option<DownloadFileRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadFileRef {
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionLibrary {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    pub rules: Option<Vec<LibraryRule>>,
    pub natives: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<LibraryArtifact>,
    pub classifiers: Option<HashMap<String, LibraryArtifact>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryArtifact {
    pub path: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryRule {
    pub action: String,
    pub os: Option<OsRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

/// Checks if library rules allow downloading/loading on the current operating system (Windows).
pub fn is_rule_allowed(rules: Option<&[LibraryRule]>) -> bool {
    let rules = match rules {
        Some(r) if !r.is_empty() => r,
        _ => return true,
    };

    let mut allowed = false;

    for rule in rules {
        let applies = match &rule.os {
            Some(os) => {
                let os_match = match &os.name {
                    Some(name) => name == "windows",
                    None => true,
                };
                let arch_match = match &os.arch {
                    Some(arch) => arch == "x86" || arch == "x64" || arch == "x86_64",
                    None => true,
                };
                os_match && arch_match
            }
            None => true,
        };

        if applies {
            allowed = rule.action == "allow";
        }
    }

    allowed
}

/// Fetches the official Mojang version manifest (cached in game_dir/versions).
pub async fn fetch_version_manifest(
    client: &reqwest::Client,
    game_dir: &Path,
) -> Result<VersionManifest, Box<dyn std::error::Error + Send + Sync>> {
    let manifest_path = crate::paths::get_versions_dir(game_dir).join("version_manifest_v2.json");

    // Fetch from Mojang
    match client.get(MOJANG_MANIFEST_URL).send().await {
        Ok(resp) if resp.status().is_success() => {
            let bytes = resp.bytes().await?;
            let manifest: VersionManifest = serde_json::from_slice(&bytes)?;
            let _ = tokio::fs::write(&manifest_path, &bytes).await;
            return Ok(manifest);
        }
        _ => {
            // Fallback to cached file if offline
            if manifest_path.exists() {
                let content = tokio::fs::read_to_string(&manifest_path).await?;
                let manifest: VersionManifest = serde_json::from_str(&content)?;
                return Ok(manifest);
            }
        }
    }

    Err("Failed to load Minecraft version manifest from Mojang and no local cache was found".into())
}

/// Fetches or reads the detailed version JSON (e.g. 1.20.1.json).
pub async fn fetch_version_detail(
    client: &reqwest::Client,
    game_dir: &Path,
    version_id: &str,
    manifest: Option<&VersionManifest>,
) -> Result<VersionDetail, Box<dyn std::error::Error + Send + Sync>> {
    let json_path = crate::paths::get_version_json(game_dir, version_id);

    // If local version JSON exists, verify it parses
    if json_path.exists() {
        if let Ok(content) = tokio::fs::read_to_string(&json_path).await {
            if let Ok(detail) = serde_json::from_str::<VersionDetail>(&content) {
                return Ok(detail);
            }
        }
    }

    // Find version in manifest
    let version_url = if let Some(man) = manifest {
        man.versions
            .iter()
            .find(|v| v.id == version_id)
            .map(|v| v.url.clone())
    } else {
        None
    };

    let url = match version_url {
        Some(u) => u,
        None => {
            let manifest = fetch_version_manifest(client, game_dir).await?;
            manifest
                .versions
                .iter()
                .find(|v| v.id == version_id)
                .map(|v| v.url.clone())
                .ok_or_else(|| format!("Minecraft version '{}' not found in Mojang manifest", version_id))?
        }
    };

    let resp = client.get(&url).send().await?;
    let bytes = resp.bytes().await?;
    let detail: VersionDetail = serde_json::from_slice(&bytes)?;

    // Cache locally
    if let Some(parent) = json_path.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }
    let _ = tokio::fs::write(&json_path, &bytes).await;

    Ok(detail)
}

/// Builds the download task list for all libraries required on Windows.
pub fn get_required_libraries(
    game_dir: &Path,
    detail: &VersionDetail,
) -> (Vec<crate::downloader::DownloadTask>, Vec<PathBuf>) {
    let mut tasks = Vec::new();
    let mut classpath_paths = Vec::new();
    let libs_dir = crate::paths::get_libraries_dir(game_dir);

    for lib in &detail.libraries {
        if !is_rule_allowed(lib.rules.as_deref()) {
            continue;
        }

        if let Some(downloads) = &lib.downloads {
            // Main artifact
            if let Some(artifact) = &downloads.artifact {
                let dest = libs_dir.join(&artifact.path);
                classpath_paths.push(dest.clone());

                tasks.push(crate::downloader::DownloadTask {
                    url: artifact.url.clone(),
                    dest,
                    sha1: Some(artifact.sha1.clone()),
                    size: Some(artifact.size),
                });
            }

            // Windows natives (legacy versions)
            if let Some(classifiers) = &downloads.classifiers {
                if let Some(native_classifier) = lib.natives.as_ref().and_then(|n| n.get("windows")) {
                    let formatted_key = native_classifier.replace("${arch}", "64");
                    if let Some(native_artifact) = classifiers.get(&formatted_key) {
                        let dest = libs_dir.join(&native_artifact.path);
                        tasks.push(crate::downloader::DownloadTask {
                            url: native_artifact.url.clone(),
                            dest,
                            sha1: Some(native_artifact.sha1.clone()),
                            size: Some(native_artifact.size),
                        });
                    }
                }
            }
        }
    }

    (tasks, classpath_paths)
}

/// Fetches asset index and returns download tasks for all asset objects.
pub async fn get_required_assets(
    client: &reqwest::Client,
    game_dir: &Path,
    detail: &VersionDetail,
) -> Result<Vec<crate::downloader::DownloadTask>, Box<dyn std::error::Error + Send + Sync>> {
    let asset_index_ref = match &detail.asset_index {
        Some(a) => a,
        None => return Ok(Vec::new()),
    };

    let index_dest = crate::paths::get_indexes_dir(game_dir).join(format!("{}.json", asset_index_ref.id));

    // Download index JSON if missing or invalid
    if !crate::downloader::is_file_valid(&index_dest, Some(&asset_index_ref.sha1), Some(asset_index_ref.size)) {
        crate::downloader::download_single(client, &asset_index_ref.url, &index_dest, Some(&asset_index_ref.sha1)).await?;
    }

    let index_content = tokio::fs::read_to_string(&index_dest).await?;
    let index: AssetIndex = serde_json::from_str(&index_content)?;
    let objects_dir = crate::paths::get_objects_dir(game_dir);

    let mut tasks = Vec::with_capacity(index.objects.len());
    for (_path, obj) in index.objects {
        let prefix = &obj.hash[..2];
        let url = format!("{}/{}/{}", MINECRAFT_RESOURCES_BASE, prefix, obj.hash);
        let dest = objects_dir.join(prefix).join(&obj.hash);

        tasks.push(crate::downloader::DownloadTask {
            url,
            dest,
            sha1: Some(obj.hash),
            size: Some(obj.size),
        });
    }

    Ok(tasks)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McVersionEntry {
    pub id: String,
    #[serde(rename = "mcVersion")]
    pub mc_version: String,
    #[serde(rename = "mcType")]
    pub mc_type: String,
    pub loader: String,
}

pub async fn list_version_entries(
    client: &reqwest::Client,
    game_dir: &Path,
) -> Result<Vec<McVersionEntry>, Box<dyn std::error::Error + Send + Sync>> {
    let manifest = fetch_version_manifest(client, game_dir).await?;
    let mut entries = Vec::new();

    for v in manifest.versions {
        let is_rel = v.release_type == "release";
        let ver = v.id.clone();

        // Fabric (first priority for modded)
        if is_rel {
            entries.push(McVersionEntry {
                id: format!("fabric:{}", ver),
                mc_version: ver.clone(),
                mc_type: v.release_type.clone(),
                loader: "fabric".to_string(),
            });
        }

        // Vanilla
        entries.push(McVersionEntry {
            id: format!("vanilla:{}", ver),
            mc_version: ver.clone(),
            mc_type: v.release_type.clone(),
            loader: "vanilla".to_string(),
        });

        // Forge
        if is_rel && (ver.starts_with("1.20") || ver.starts_with("1.19") || ver.starts_with("1.18") || ver.starts_with("1.16") || ver == "1.12.2") {
            entries.push(McVersionEntry {
                id: format!("forge:{}", ver),
                mc_version: ver.clone(),
                mc_type: v.release_type.clone(),
                loader: "forge".to_string(),
            });
        }
    }

    Ok(entries)
}

