// NeoTerra Minecraft Launcher — OAuth 2.0 Local Callback Server (Google, Discord)
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

const OAUTH_PORT: u16 = 47824;
const OAUTH_CALLBACK_PATH: &str = "/auth/callback";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OAuthPageStrings {
    pub success_title: Option<String>,
    pub success_message: Option<String>,
    pub error_title: Option<String>,
    pub error_message: Option<String>,
}

pub struct OAuthServer {
    is_running: Arc<AtomicBool>,
    code_result: Arc<Mutex<Option<Result<String, String>>>>,
    abort_handle: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
}

impl OAuthServer {
    pub fn new() -> Self {
        Self {
            is_running: Arc::new(AtomicBool::new(false)),
            code_result: Arc::new(Mutex::new(None)),
            abort_handle: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn begin(&self, page: Option<OAuthPageStrings>) -> Result<(), String> {
        self.cancel().await;

        let listener = match TcpListener::bind(format!("127.0.0.1:{}", OAUTH_PORT)).await {
            Ok(l) => l,
            Err(e) => {
                if e.kind() == std::io::ErrorKind::AddrInUse {
                    return Err("port-busy".to_string());
                }
                return Err(format!("failed: {}", e));
            }
        };

        self.is_running.store(true, Ordering::SeqCst);
        *self.code_result.lock().await = None;

        let is_running = self.is_running.clone();
        let result_store = self.code_result.clone();

        let handle = tokio::spawn(async move {
            let timeout = tokio::time::sleep(tokio::time::Duration::from_secs(120));
            tokio::pin!(timeout);

            loop {
                tokio::select! {
                    _ = &mut timeout => {
                        *result_store.lock().await = Some(Err("timeout".to_string()));
                        break;
                    }
                    accept_res = listener.accept() => {
                        if let Ok((mut socket, _)) = accept_res {
                            let mut buf = [0u8; 4096];
                            if let Ok(n) = socket.read(&mut buf).await {
                                let request = String::from_utf8_lossy(&buf[..n]);
                                if let Some(first_line) = request.lines().next() {
                                    if first_line.starts_with("GET ") {
                                        let parts: Vec<&str> = first_line.split_whitespace().collect();
                                        if parts.len() >= 2 {
                                            let full_path = parts[1];
                                            if full_path.starts_with(OAUTH_CALLBACK_PATH) {
                                                let outcome = parse_oauth_query(full_path);
                                                let is_ok = outcome.is_ok();

                                                let html = render_oauth_html(&page, is_ok);
                                                let response = format!(
                                                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                                    html.len(),
                                                    html
                                                );

                                                let _ = socket.write_all(response.as_bytes()).await;
                                                let _ = socket.flush().await;

                                                *result_store.lock().await = Some(outcome);
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            is_running.store(false, Ordering::SeqCst);
        });

        *self.abort_handle.lock().await = Some(handle);
        Ok(())
    }

    pub async fn await_callback(&self) -> Result<String, String> {
        let start = std::time::Instant::now();
        loop {
            if let Some(res) = self.code_result.lock().await.clone() {
                return res;
            }

            if !self.is_running.load(Ordering::SeqCst) && start.elapsed().as_secs() > 1 {
                return Err("cancelled".to_string());
            }

            if start.elapsed().as_secs() > 125 {
                return Err("timeout".to_string());
            }

            tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
        }
    }

    pub async fn cancel(&self) {
        self.is_running.store(false, Ordering::SeqCst);
        if let Some(handle) = self.abort_handle.lock().await.take() {
            handle.abort();
        }
        *self.code_result.lock().await = Some(Err("cancelled".to_string()));
    }
}

fn parse_oauth_query(path: &str) -> Result<String, String> {
    if let Some(pos) = path.find('?') {
        let query = &path[pos + 1..];
        for pair in query.split('&') {
            let mut kv = pair.split('=');
            if let (Some(k), Some(v)) = (kv.next(), kv.next()) {
                if k == "code" || k == "session" {
                    return Ok(v.to_string());
                } else if k == "error" {
                    if v == "access_denied" {
                        return Err("denied".to_string());
                    }
                    return Err(format!("failed:{}", v));
                }
            }
        }
    }
    Err("failed".to_string())
}

fn render_oauth_html(page: &Option<OAuthPageStrings>, ok: bool) -> String {
    let title = if ok {
        page.as_ref().and_then(|p| p.success_title.as_deref()).unwrap_or("Kirish muvaffaqiyatli")
    } else {
        page.as_ref().and_then(|p| p.error_title.as_deref()).unwrap_or("Kirish amalga oshmadi")
    };

    let message = if ok {
        page.as_ref().and_then(|p| p.success_message.as_deref()).unwrap_or("Bu oynani yopib, NeoTerra launcherga qayting.")
    } else {
        page.as_ref().and_then(|p| p.error_message.as_deref()).unwrap_or("Launcherga qaytib, qayta urinib ko'ring.")
    };

    let accent = if ok { "#2ECC71" } else { "#E74C3C" };
    let icon_svg = if ok {
        r##"<path d="M5 13l4 4L19 7" stroke="#2ECC71" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>"##
    } else {
        r##"<path d="M6 18L18 6M6 6l12 12" stroke="#E74C3C" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>"##
    };

    format!(
        r##"<!doctype html>
<html lang="uz">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>NeoTerra Launcher</title>
  <style>
    body {{
      margin: 0;
      height: 100vh;
      display: flex;
      align-items: center;
      justify-content: center;
      background: #080c0a;
      color: #edf1ef;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    }}
    .card {{
      background: #0e1411;
      border: 1px solid rgba(255,255,255,0.08);
      border-radius: 16px;
      padding: 40px 32px;
      text-align: center;
      max-width: 380px;
      box-shadow: 0 20px 50px rgba(0,0,0,0.6);
    }}
    .icon {{
      width: 64px;
      height: 64px;
      margin: 0 auto 20px;
      display: flex;
      align-items: center;
      justify-content: center;
      border-radius: 50%;
      background: rgba(255,255,255,0.03);
      border: 2px solid {};
      box-shadow: 0 0 25px {}44;
    }}
    h1 {{ margin: 0 0 10px; font-size: 20px; font-weight: 700; }}
    p {{ margin: 0 0 24px; color: #8a9690; font-size: 14px; line-height: 1.5; }}
    .brand {{ font-size: 11px; letter-spacing: 0.15em; text-transform: uppercase; color: #405047; font-weight: 700; }}
  </style>
</head>
<body>
  <div class="card">
    <div class="icon"><svg width="32" height="32" viewBox="0 0 24 24" fill="none">{}</svg></div>
    <h1>{}</h1>
    <p>{}</p>
    <div class="brand">NeoTerra Platformasi</div>
  </div>
</body>
</html>"##,
        accent, accent, icon_svg, title, message
    )
}
