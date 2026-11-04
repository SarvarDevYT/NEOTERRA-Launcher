// NeoTerra Minecraft Launcher — High-Performance Game Launcher Engine
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LaunchRequest {
    pub version_id: String,
    pub username: String,
    pub uuid: Option<String>,
    pub access_token: Option<String>,
    pub ram_mb: Option<u32>,
    pub java_path: Option<String>,
    pub jvm_args: Option<Vec<String>>,
    pub server_address: Option<String>,
    pub server_port: Option<u16>,
    pub loader: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LaunchEvent {
    pub stage: String,
    pub progress: f32,
    pub message: String,
    pub details: Option<String>,
}

pub struct LauncherEngine {
    client: reqwest::Client,
    cancel_flag: Arc<AtomicBool>,
}

impl LauncherEngine {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .pool_max_idle_per_host(32)
            .build()
            .unwrap_or_default();

        Self {
            client,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    pub async fn launch<F>(
        &self,
        req: LaunchRequest,
        game_dir: &Path,
        event_cb: F,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
    where
        F: Fn(LaunchEvent) + Send + Sync + 'static,
    {
        self.cancel_flag.store(false, Ordering::SeqCst);
        let event_cb = Arc::new(event_cb);

        // 1. Ensure game directories
        crate::paths::ensure_game_dirs(game_dir)?;

        event_cb(LaunchEvent {
            stage: "manifest".to_string(),
            progress: 5.0,
            message: format!("Versiya ma'lumotlari tekshirilmoqda: {}", req.version_id),
            details: None,
        });

        // 2. Fetch Version Details
        let detail = crate::manifest::fetch_version_detail(&self.client, game_dir, &req.version_id, None).await?;

        if self.cancel_flag.load(Ordering::SeqCst) {
            return Err("Ishga tushirish bekor qilindi".into());
        }

        // 3. Download Client JAR
        if let Some(downloads) = &detail.downloads {
            if let Some(client_ref) = &downloads.client {
                let client_jar_path = crate::paths::get_version_jar(game_dir, &req.version_id);
                if !crate::downloader::is_file_valid(&client_jar_path, Some(&client_ref.sha1), Some(client_ref.size)) {
                    event_cb(LaunchEvent {
                        stage: "client_jar".to_string(),
                        progress: 15.0,
                        message: format!("Minecraft {} mijoz fayli yuklanmoqda...", req.version_id),
                        details: None,
                    });
                    crate::downloader::download_single(&self.client, &client_ref.url, &client_jar_path, Some(&client_ref.sha1)).await?;
                }
            }
        }

        if self.cancel_flag.load(Ordering::SeqCst) {
            return Err("Ishga tushirish bekor qilindi".into());
        }

        // 4. Download Required Libraries
        event_cb(LaunchEvent {
            stage: "libraries".to_string(),
            progress: 30.0,
            message: "Kutubxonalar tekshirilmoqda...".to_string(),
            details: None,
        });

        let (lib_tasks, mut classpath_paths) = crate::manifest::get_required_libraries(game_dir, &detail);

        let cb_lib = event_cb.clone();
        crate::downloader::download_batch(&self.client, lib_tasks, 16, move |p| {
            let scaled_pct = 30.0 + (p.percent * 0.25);
            cb_lib(LaunchEvent {
                stage: "libraries".to_string(),
                progress: scaled_pct,
                message: format!("Kutubxonalar yuklanmoqda ({}/{}): {}", p.completed_files, p.total_files, p.current_file),
                details: None,
            });
        }).await?;

        if self.cancel_flag.load(Ordering::SeqCst) {
            return Err("Ishga tushirish bekor qilindi".into());
        }

        // 5. Download Assets
        event_cb(LaunchEvent {
            stage: "assets".to_string(),
            progress: 55.0,
            message: "O'yin resurslari (ovozlar, teksturalar) tekshirilmoqda...".to_string(),
            details: None,
        });

        let asset_tasks = crate::manifest::get_required_assets(&self.client, game_dir, &detail).await?;
        let cb_assets = event_cb.clone();
        crate::downloader::download_batch(&self.client, asset_tasks, 24, move |p| {
            let scaled_pct = 55.0 + (p.percent * 0.25);
            cb_assets(LaunchEvent {
                stage: "assets".to_string(),
                progress: scaled_pct,
                message: format!("Resurslar yuklanmoqda ({}/{}): {}", p.completed_files, p.total_files, p.current_file),
                details: None,
            });
        }).await?;

        if self.cancel_flag.load(Ordering::SeqCst) {
            return Err("Ishga tushirish bekor qilindi".into());
        }

        // 6. Check / Install Java
        let required_java = crate::java::get_required_java_version(&req.version_id, Some(&detail));
        let java_path = if let Some(custom_java) = &req.java_path {
            PathBuf::from(custom_java)
        } else {
            match crate::java::find_java_for_version(game_dir, required_java) {
                Some(p) => p,
                None => {
                    event_cb(LaunchEvent {
                        stage: "java_download".to_string(),
                        progress: 85.0,
                        message: format!("Java {} JRE avtomatik yuklanmoqda...", required_java),
                        details: None,
                    });
                    let cb_java = event_cb.clone();
                    crate::java::install_adoptium_jre(&self.client, game_dir, required_java, move |p| {
                        cb_java(LaunchEvent {
                            stage: "java_download".to_string(),
                            progress: 85.0 + (p.percent * 0.10),
                            message: format!("Java {} o'rnatilmoqda...", required_java),
                            details: None,
                        });
                    }).await?
                }
            }
        };

        // 7. Assemble Classpath
        let client_jar = crate::paths::get_version_jar(game_dir, &req.version_id);
        if client_jar.exists() {
            classpath_paths.push(client_jar);
        }

        let classpath_str = classpath_paths
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect::<Vec<String>>()
            .join(";");

        // 8. Prepare Command
        let mut cmd = Command::new(&java_path);

        // Memory
        let ram_mb = req.ram_mb.unwrap_or(4096);
        cmd.arg("-Xms512M");
        cmd.arg(format!("-Xmx{}M", ram_mb));

        // JVM standard flags
        cmd.arg("-XX:+UnlockExperimentalVMOptions");
        cmd.arg("-XX:+UseG1GC");
        cmd.arg("-XX:G1NewSizePercent=20");
        cmd.arg("-XX:G1ReservePercent=20");
        cmd.arg("-XX:MaxGCPauseMillis=50");
        cmd.arg("-XX:G1HeapRegionSize=32M");
        cmd.arg("-Dminecraft.launcher.brand=NeoTerra");
        cmd.arg("-Dminecraft.launcher.version=1.6.2");

        // Custom JVM args
        if let Some(extra_jvm) = &req.jvm_args {
            for arg in extra_jvm {
                cmd.arg(arg);
            }
        }

        // Classpath
        cmd.arg("-cp");
        cmd.arg(&classpath_str);

        // Main class
        cmd.arg(&detail.main_class);

        // Game Directory
        let instance_dir = req.loader.as_deref().map(|l| crate::paths::get_instance_dir(game_dir, &req.version_id, l)).unwrap_or_else(|| game_dir.to_path_buf());
        if !instance_dir.exists() {
            let _ = std::fs::create_dir_all(&instance_dir);
        }

        let asset_index_id = detail.asset_index.as_ref().map(|a| a.id.as_str()).unwrap_or("legacy");

        // Game Arguments
        let uuid = req.uuid.unwrap_or_else(|| "00000000-0000-0000-0000-000000000000".to_string());
        let token = req.access_token.unwrap_or_else(|| "offline_token".to_string());

        cmd.arg("--username").arg(&req.username);
        cmd.arg("--version").arg(&req.version_id);
        cmd.arg("--gameDir").arg(instance_dir.to_string_lossy().to_string());
        cmd.arg("--assetsDir").arg(crate::paths::get_assets_dir(game_dir).to_string_lossy().to_string());
        cmd.arg("--assetIndex").arg(asset_index_id);
        cmd.arg("--uuid").arg(&uuid);
        cmd.arg("--accessToken").arg(&token);
        cmd.arg("--userType").arg("msa");
        cmd.arg("--versionType").arg("NeoTerra");

        if let Some(srv) = &req.server_address {
            cmd.arg("--server").arg(srv);
            if let Some(port) = req.server_port {
                cmd.arg("--port").arg(port.to_string());
            }
        }

        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        event_cb(LaunchEvent {
            stage: "spawning".to_string(),
            progress: 100.0,
            message: "Minecraft ishga tushirilmoqda...".to_string(),
            details: None,
        });

        let mut child = cmd.spawn()?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let cb_out = event_cb.clone();
        if let Some(stdout) = stdout {
            tokio::spawn(async move {
                let mut reader = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    cb_out(LaunchEvent {
                        stage: "stdout".to_string(),
                        progress: 100.0,
                        message: line,
                        details: None,
                    });
                }
            });
        }

        let cb_err = event_cb.clone();
        if let Some(stderr) = stderr {
            tokio::spawn(async move {
                let mut reader = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    cb_err(LaunchEvent {
                        stage: "stderr".to_string(),
                        progress: 100.0,
                        message: line,
                        details: None,
                    });
                }
            });
        }

        event_cb(LaunchEvent {
            stage: "running".to_string(),
            progress: 100.0,
            message: "O'yin muvaffaqiyatli ishga tushdi!".to_string(),
            details: None,
        });

        // Monitor process completion in background
        tokio::spawn(async move {
            match child.wait().await {
                Ok(status) => {
                    let code = status.code().unwrap_or(-1);
                    event_cb(LaunchEvent {
                        stage: if status.success() { "closed".to_string() } else { "crashed".to_string() },
                        progress: 0.0,
                        message: format!("O'yin jarayoni tugadi (kod: {})", code),
                        details: Some(format!("Exit code: {}", code)),
                    });
                }
                Err(e) => {
                    event_cb(LaunchEvent {
                        stage: "error".to_string(),
                        progress: 0.0,
                        message: format!("Jarayon xatosi: {}", e),
                        details: None,
                    });
                }
            }
        });

        Ok(())
    }
}

