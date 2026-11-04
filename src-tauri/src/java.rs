// NeoTerra Minecraft Launcher — Java Detection, Management & Adoptium Auto-Downloader
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct JavaInfo {
    pub path: String,
    pub major_version: u32,
    pub is_64bit: bool,
    pub vendor: String,
}

/// Determines the required Java major version for a given Minecraft version.
pub fn get_required_java_version(version_id: &str, detail: Option<&crate::manifest::VersionDetail>) -> u32 {
    if let Some(detail) = detail {
        if let Some(req) = &detail.java_version {
            return req.major_version;
        }
    }

    // Heuristic parser based on version number
    let clean_ver = version_id.trim();
    if clean_ver.starts_with("1.21") || clean_ver.starts_with("1.20.5") || clean_ver.starts_with("1.20.6") {
        21
    } else if clean_ver.starts_with("1.18") || clean_ver.starts_with("1.19") || clean_ver.starts_with("1.20") {
        17
    } else if clean_ver.starts_with("1.17") {
        17
    } else {
        8
    }
}

/// Probes a java.exe or javaw.exe binary to extract its major version and architecture.
pub fn probe_java_binary(bin_path: &Path) -> Option<JavaInfo> {
    if !bin_path.exists() {
        return None;
    }

    let java_exe = if bin_path.file_name().map(|n| n == "javaw.exe").unwrap_or(false) {
        bin_path.with_file_name("java.exe")
    } else {
        bin_path.to_path_buf()
    };

    let target = if java_exe.exists() { &java_exe } else { bin_path };

    let output = Command::new(target).arg("-version").output().ok()?;
    let stderr_str = String::from_utf8_lossy(&output.stderr);
    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let combined = format!("{}\n{}", stderr_str, stdout_str);

    let is_64bit = combined.contains("64-Bit") || combined.contains("x86_64") || combined.contains("amd64");

    // Look for version "..."
    let major_version = parse_java_version(&combined)?;

    let vendor = if combined.contains("Adoptium") || combined.contains("Temurin") {
        "Eclipse Adoptium".to_string()
    } else if combined.contains("Oracle") {
        "Oracle".to_string()
    } else if combined.contains("BellSoft") || combined.contains("Liberica") {
        "BellSoft".to_string()
    } else if combined.contains("Zulu") || combined.contains("Azul") {
        "Azul Systems".to_string()
    } else if combined.contains("Microsoft") {
        "Microsoft".to_string()
    } else {
        "OpenJDK".to_string()
    };

    Some(JavaInfo {
        path: bin_path.to_string_lossy().to_string(),
        major_version,
        is_64bit,
        vendor,
    })
}

fn parse_java_version(output: &str) -> Option<u32> {
    for line in output.lines() {
        if line.contains("version \"") {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() >= 2 {
                let ver_str = parts[1];
                if ver_str.starts_with("1.8") {
                    return Some(8);
                }
                let segs: Vec<&str> = ver_str.split('.').collect();
                if let Some(first) = segs.first() {
                    if let Ok(num) = first.parse::<u32>() {
                        return Some(num);
                    }
                }
            }
        }
    }
    None
}

/// Finds the best Java binary matching the required major version.
pub fn find_java_for_version(game_dir: &Path, required_major: u32) -> Option<PathBuf> {
    // 1. Check NeoTerra local runtime directory
    let local_runtime = crate::paths::get_runtime_dir(game_dir).join(format!("java-{}", required_major));
    let local_javaw = local_runtime.join("bin").join("javaw.exe");
    if local_javaw.exists() {
        return Some(local_javaw);
    }
    let local_java = local_runtime.join("bin").join("java.exe");
    if local_java.exists() {
        return Some(local_java);
    }

    // 2. Check standard Windows installations
    let search_roots = [
        PathBuf::from(r"C:\Program Files\Java"),
        PathBuf::from(r"C:\Program Files\Eclipse Adoptium"),
        PathBuf::from(r"C:\Program Files\BellSoft"),
        PathBuf::from(r"C:\Program Files\Zulu"),
        PathBuf::from(r"C:\Program Files\Microsoft"),
    ];

    for root in &search_roots {
        if root.exists() {
            if let Ok(entries) = std::fs::read_dir(root) {
                for entry in entries.flatten() {
                    let javaw = entry.path().join("bin").join("javaw.exe");
                    if javaw.exists() {
                        if let Some(info) = probe_java_binary(&javaw) {
                            if info.major_version == required_major && info.is_64bit {
                                return Some(javaw);
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Check JAVA_HOME
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        let home_javaw = PathBuf::from(java_home).join("bin").join("javaw.exe");
        if home_javaw.exists() {
            if let Some(info) = probe_java_binary(&home_javaw) {
                if info.major_version == required_major {
                    return Some(home_javaw);
                }
            }
        }
    }

    None
}

/// Downloads and installs Adoptium Temurin JRE for the given major version into <game_dir>/runtime/java-<major>.
pub async fn install_adoptium_jre<F>(
    client: &reqwest::Client,
    game_dir: &Path,
    major_version: u32,
    progress_cb: F,
) -> Result<PathBuf, Box<dyn std::error::Error + Send + Sync>>
where
    F: Fn(crate::downloader::DownloadProgress) + Send + Sync + 'static,
{
    let target_dir = crate::paths::get_runtime_dir(game_dir).join(format!("java-{}", major_version));
    let javaw = target_dir.join("bin").join("javaw.exe");
    if javaw.exists() {
        return Ok(javaw);
    }

    let download_url = format!(
        "https://api.adoptium.net/v3/binary/latest/{}/ga/windows/x64/jre/hotspot/normal/eclipse?project=jdk",
        major_version
    );

    let temp_zip = crate::paths::get_runtime_dir(game_dir).join(format!("adoptium-jre-{}.zip", major_version));

    // Download zip
    crate::downloader::download_single(client, &download_url, &temp_zip, None).await?;

    progress_cb(crate::downloader::DownloadProgress {
        total_files: 1,
        completed_files: 1,
        total_bytes: 50_000_000,
        downloaded_bytes: 50_000_000,
        current_file: format!("Extracting Java {}...", major_version),
        percent: 95.0,
    });

    // Extract zip
    let file = std::fs::File::open(&temp_zip)?;
    let mut archive = zip::ZipArchive::new(file)?;

    let temp_extract = crate::paths::get_runtime_dir(game_dir).join(format!("temp_extract_{}", major_version));
    if temp_extract.exists() {
        let _ = std::fs::remove_dir_all(&temp_extract);
    }
    std::fs::create_dir_all(&temp_extract)?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let outpath = match file.enclosed_name() {
            Some(path) => temp_extract.join(path),
            None => continue,
        };

        if file.name().ends_with('/') {
            std::fs::create_dir_all(&outpath)?;
        } else {
            if let Some(p) = outpath.parent() {
                if !p.exists() {
                    std::fs::create_dir_all(p)?;
                }
            }
            let mut outfile = std::fs::File::create(&outpath)?;
            std::io::copy(&mut file, &mut outfile)?;
        }
    }

    // Adoptium archives have a root folder like "jdk-21.0.3+9-jre"
    // Find the inner directory containing "bin"
    let mut root_found = temp_extract.clone();
    if let Ok(entries) = std::fs::read_dir(&temp_extract) {
        for entry in entries.flatten() {
            if entry.path().is_dir() && entry.path().join("bin").exists() {
                root_found = entry.path();
                break;
            }
        }
    }

    if target_dir.exists() {
        let _ = std::fs::remove_dir_all(&target_dir);
    }
    std::fs::create_dir_all(&target_dir)?;

    // Move all files from root_found to target_dir
    if let Ok(entries) = std::fs::read_dir(&root_found) {
        for entry in entries.flatten() {
            let dest = target_dir.join(entry.file_name());
            let _ = std::fs::rename(entry.path(), dest);
        }
    }

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_extract);
    let _ = std::fs::remove_file(&temp_zip);

    if javaw.exists() {
        Ok(javaw)
    } else {
        let java_exe = target_dir.join("bin").join("java.exe");
        if java_exe.exists() {
            Ok(java_exe)
        } else {
            Err(format!("Failed to locate javaw.exe in extracted Java {}", major_version).into())
        }
    }
}

