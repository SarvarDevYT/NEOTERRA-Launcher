// NeoTerra Minecraft Launcher — Ultra-Fast Multi-Threaded Downloader
use futures_util::StreamExt;
use sha1::{Digest, Sha1};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::sync::Semaphore;

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DownloadProgress {
    pub total_files: usize,
    pub completed_files: usize,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub current_file: String,
    pub percent: f32,
}

/// Computes SHA-1 hash of an existing file.
pub fn compute_sha1(path: &Path) -> Option<String> {
    if !path.exists() {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha1::new();
    let mut buffer = [0u8; 65536];

    loop {
        let bytes_read = file.read(&mut buffer).ok()?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }

    Some(format!("{:x}", hasher.finalize()))
}

/// Verifies if file exists and matches the expected SHA-1 hash.
pub fn is_file_valid(path: &Path, expected_sha1: Option<&str>, expected_size: Option<u64>) -> bool {
    if !path.exists() {
        return false;
    }

    if let Some(expected_size) = expected_size {
        if let Ok(metadata) = path.metadata() {
            if metadata.len() != expected_size {
                return false;
            }
        } else {
            return false;
        }
    }

    if let Some(expected_hash) = expected_sha1 {
        if let Some(actual_hash) = compute_sha1(path) {
            return actual_hash.eq_ignore_ascii_case(expected_hash);
        }
        return false;
    }

    true
}

/// Downloads a single file with streaming, sha1 verification, and atomic rename.
pub async fn download_single(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let response = client.get(url).send().await?;
    if !response.status().is_success() {
        return Err(format!("Download failed for {}: HTTP {}", url, response.status()).into());
    }

    let tmp_dest = dest.with_extension(format!("tmp_{}", std::process::id()));
    let mut tmp_file = std::fs::File::create(&tmp_dest)?;
    let mut hasher = Sha1::new();

    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        tmp_file.write_all(&chunk)?;
    }
    tmp_file.flush()?;
    drop(tmp_file);

    if let Some(expected) = expected_sha1 {
        let computed = format!("{:x}", hasher.finalize());
        if !computed.eq_ignore_ascii_case(expected) {
            let _ = std::fs::remove_file(&tmp_dest);
            return Err(format!("Hash mismatch for {}: expected {}, got {}", dest.display(), expected, computed).into());
        }
    }

    // Atomic rename
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&tmp_dest, dest)?;

    Ok(())
}

/// Downloads multiple files in parallel using an async semaphore pool.
pub async fn download_batch<F>(
    client: &reqwest::Client,
    tasks: Vec<DownloadTask>,
    concurrency: usize,
    progress_callback: F,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    F: Fn(DownloadProgress) + Send + Sync + 'static,
{
    let mut pending_tasks = Vec::new();
    let mut total_bytes: u64 = 0;

    // Filter out already valid files
    for task in tasks {
        if is_file_valid(&task.dest, task.sha1.as_deref(), task.size) {
            continue;
        }
        if let Some(size) = task.size {
            total_bytes += size;
        }
        pending_tasks.push(task);
    }

    if pending_tasks.is_empty() {
        progress_callback(DownloadProgress {
            total_files: 0,
            completed_files: 0,
            total_bytes: 0,
            downloaded_bytes: 0,
            current_file: String::new(),
            percent: 100.0,
        });
        return Ok(());
    }

    let total_files = pending_tasks.len();
    let completed_files = Arc::new(AtomicUsize::new(0));
    let downloaded_bytes = Arc::new(AtomicU64::new(0));
    let progress_cb = Arc::new(progress_callback);

    let semaphore = Arc::new(Semaphore::new(concurrency));
    let mut handles = Vec::with_capacity(total_files);

    for task in pending_tasks {
        let sem = semaphore.clone();
        let client = client.clone();
        let comp_files = completed_files.clone();
        let down_bytes = downloaded_bytes.clone();
        let cb = progress_cb.clone();

        let handle = tokio::spawn(async move {
            let _permit = sem.acquire().await.map_err(|e| e.to_string())?;

            let file_name = task
                .dest
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
                .to_string();

            let task_size = task.size.unwrap_or(0);

            // Retry up to 3 times on transient network error
            let mut last_err = None;
            for attempt in 1..=3 {
                match download_single(&client, &task.url, &task.dest, task.sha1.as_deref()).await {
                    Ok(_) => {
                        let c = comp_files.fetch_add(1, Ordering::SeqCst) + 1;
                        let d = down_bytes.fetch_add(task_size, Ordering::SeqCst) + task_size;
                        let pct = if total_files > 0 {
                            (c as f32 / total_files as f32) * 100.0
                        } else {
                            100.0
                        };

                        cb(DownloadProgress {
                            total_files,
                            completed_files: c,
                            total_bytes,
                            downloaded_bytes: d,
                            current_file: file_name.clone(),
                            percent: pct,
                        });
                        return Ok(());
                    }
                    Err(e) => {
                        last_err = Some(e);
                        if attempt < 3 {
                            tokio::time::sleep(tokio::time::Duration::from_millis(300 * attempt)).await;
                        }
                    }
                }
            }

            Err(last_err.map(|e| e.to_string()).unwrap_or_else(|| "Download failed".to_string()))
        });

        handles.push(handle);
    }

    for handle in handles {
        match handle.await {
            Ok(result) => {
                if let Err(e) = result {
                    return Err(e.into());
                }
            }
            Err(e) => return Err(e.into()),
        }
    }

    Ok(())
}

