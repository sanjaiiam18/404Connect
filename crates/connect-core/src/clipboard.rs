use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use chrono::Utc;
use connect_protocol::{ClipboardUpdatePayload, MAX_CLIPBOARD_TEXT_BYTES};
use connect_security::sha256_hex;
use tokio::process::Command;
use tokio::time;
use tracing::debug;

use crate::error::CoreError;

/// Abstraction over desktop clipboard access so tests can run headlessly without touching the host clipboard.
#[async_trait]
pub trait ClipboardAdapter: Send + Sync {
    async fn read_text(&self) -> Result<Option<(String, bool /*sensitive_hint*/)>, CoreError>;
    async fn write_text(&self, text: &str) -> Result<(), CoreError>;
    fn backend_name(&self) -> &'static str;
}

/// In-memory clipboard adapter for deterministic unit & integration testing.
#[derive(Debug, Default)]
pub struct MemoryClipboardAdapter {
    content: Mutex<Option<(String, bool)>>,
}

impl MemoryClipboardAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_sensitive(&self, text: impl Into<String>, sensitive: bool) {
        *self.content.lock().expect("memory clipboard mutex poisoned") = Some((text.into(), sensitive));
    }
}

#[async_trait]
impl ClipboardAdapter for MemoryClipboardAdapter {
    async fn read_text(&self) -> Result<Option<(String, bool)>, CoreError> {
        Ok(self.content.lock().expect("memory clipboard mutex poisoned").clone())
    }

    async fn write_text(&self, text: &str) -> Result<(), CoreError> {
        *self.content.lock().expect("memory clipboard mutex poisoned") = Some((text.to_owned(), false));
        Ok(())
    }

    fn backend_name(&self) -> &'static str {
        "memory"
    }
}

/// Linux desktop clipboard adapter supporting KDE Klipper D-Bus, Wayland (`wl-copy`/`wl-paste`),
/// and X11/XWayland (`xclip`) fallback, with KDE password-manager hint detection.
pub struct SystemClipboardAdapter;

impl SystemClipboardAdapter {
    async fn try_klipper_read() -> Option<(String, bool)> {
        let conn = zbus::Connection::session().await.ok()?;
        let proxy = zbus::Proxy::new(
            &conn,
            "org.kde.klipper",
            "/klipper",
            "org.kde.klipper.klipper",
        )
        .await
        .ok()?;
        let text: String = proxy.call("getClipboardContents", &()).await.ok()?;
        if text.is_empty() {
            return None;
        }
        Some((text, false))
    }

    async fn try_klipper_write(text: &str) -> bool {
        let Ok(conn) = zbus::Connection::session().await else {
            return false;
        };
        let Ok(proxy) = zbus::Proxy::new(
            &conn,
            "org.kde.klipper",
            "/klipper",
            "org.kde.klipper.klipper",
        )
        .await
        else {
            return false;
        };
        proxy.call::<_, _, ()>("setClipboardContents", &(text,)).await.is_ok()
    }

    async fn run_cmd_stdout(program: &str, args: &[&str]) -> Option<String> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let output = time::timeout(Duration::from_millis(800), cmd.output())
            .await
            .ok()?
            .ok()?;
        if !output.status.success() {
            return None;
        }
        String::from_utf8(output.stdout).ok()
    }

    async fn run_cmd_stdin(program: &str, args: &[&str], input: &str) -> bool {
        use tokio::io::AsyncWriteExt;
        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let Ok(mut child) = cmd.spawn() else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input.as_bytes()).await;
            let _ = stdin.shutdown().await;
        }
        // `xclip` and `wl-copy` fork to stay clipboard owner, so give a short grace wait or check.
        matches!(
            time::timeout(Duration::from_millis(500), child.wait()).await,
            Ok(Ok(status)) if status.success()
        )
    }

    fn has_wayland() -> bool {
        std::env::var_os("WAYLAND_DISPLAY")
            .map(|v| !v.is_empty())
            .unwrap_or(false)
    }

    fn has_x11() -> bool {
        std::env::var_os("DISPLAY")
            .map(|v| !v.is_empty())
            .unwrap_or(false)
    }
}

#[async_trait]
impl ClipboardAdapter for SystemClipboardAdapter {
    async fn read_text(&self) -> Result<Option<(String, bool)>, CoreError> {
        if let Some(res) = Self::try_klipper_read().await {
            return Ok(Some(res));
        }

        if Self::has_wayland() {
            if let Some(mimes) = Self::run_cmd_stdout("wl-paste", &["--list-types"]).await {
                if mimes.contains("x-kde-passwordManagerHint") {
                    debug!("ignoring sensitive KDE password manager clipboard entry");
                    return Ok(Some((String::new(), true)));
                }
            }
            if let Some(text) = Self::run_cmd_stdout("wl-paste", &["--no-newline"]).await {
                if !text.is_empty() {
                    return Ok(Some((text, false)));
                }
            }
        }

        if Self::has_x11() {
            if let Some(targets) =
                Self::run_cmd_stdout("xclip", &["-selection", "clipboard", "-t", "TARGETS", "-o"])
                    .await
            {
                if targets.contains("x-kde-passwordManagerHint") {
                    debug!("ignoring sensitive X11/Klipper password manager clipboard entry");
                    return Ok(Some((String::new(), true)));
                }
            }
            if let Some(text) =
                Self::run_cmd_stdout("xclip", &["-selection", "clipboard", "-o"]).await
            {
                if !text.is_empty() {
                    return Ok(Some((text, false)));
                }
            }
        }

        Ok(None)
    }

    async fn write_text(&self, text: &str) -> Result<(), CoreError> {
        if Self::try_klipper_write(text).await {
            return Ok(());
        }
        if Self::has_wayland() && Self::run_cmd_stdin("wl-copy", &[], text).await {
            return Ok(());
        }
        if Self::has_x11()
            && Self::run_cmd_stdin("xclip", &["-selection", "clipboard"], text).await
        {
            return Ok(());
        }
        debug!("no active desktop clipboard backend accepted write; D-Bus/Qt bridge may still handle it");
        Ok(())
    }

    fn backend_name(&self) -> &'static str {
        if Self::has_wayland() {
            "wayland/kde"
        } else if Self::has_x11() {
            "x11"
        } else {
            "headless"
        }
    }
}

/// Checks if clipboard text appears to contain passwords, private keys, or secrets.
pub fn is_sensitive_clipboard_text(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("-----begin ") && lower.contains("private key-----") {
        return true;
    }
    for prefix in ["ghp_", "gho_", "ghu_", "glpat-", "xoxb-", "xoxp-", "sk_live_", "akia"] {
        if lower.contains(prefix) {
            return true;
        }
    }
    for marker in ["password=", "passwd=", "secret=", "api_key=", "bearer "] {
        if lower.contains(marker) {
            return true;
        }
    }
    false
}

pub fn clipboard_sha256(text: &str) -> String {
    sha256_hex(text.as_bytes())
}

#[derive(Debug, Clone)]
struct RemoteAppliedEntry {
    content_hash: String,
    applied_at: Instant,
}

/// Coordinates clipboard synchronization, loop prevention, sensitive exclusions, and reconnect queuing.
pub struct ClipboardSyncCoordinator {
    adapter: std::sync::Arc<dyn ClipboardAdapter>,
    last_remote_applied: Mutex<Option<RemoteAppliedEntry>>,
    last_seen_local_hash: Mutex<Option<String>>,
    latest_outbound: Mutex<Option<(String, String)>>, // (text, hash)
    deferred_for_device: Mutex<std::collections::HashMap<String, ClipboardUpdatePayload>>,
}

impl ClipboardSyncCoordinator {
    pub fn new(adapter: std::sync::Arc<dyn ClipboardAdapter>) -> Self {
        Self {
            adapter,
            last_remote_applied: Mutex::new(None),
            last_seen_local_hash: Mutex::new(None),
            latest_outbound: Mutex::new(None),
            deferred_for_device: Mutex::new(std::collections::HashMap::new()),
        }
    }

    pub fn adapter(&self) -> &std::sync::Arc<dyn ClipboardAdapter> {
        &self.adapter
    }

    /// Apply a remote clipboard update locally while recording its hash to prevent echo loops.
    pub async fn apply_remote(
        &self,
        payload: &ClipboardUpdatePayload,
        max_bytes: usize,
    ) -> Result<bool, CoreError> {
        payload.validate(max_bytes)?;
        if is_sensitive_clipboard_text(&payload.text) {
            return Err(CoreError::PermissionDenied(
                "refusing to apply sensitive clipboard content".into(),
            ));
        }

        let computed_hash = clipboard_sha256(&payload.text);
        if computed_hash != payload.content_hash.to_ascii_lowercase() {
            return Err(CoreError::Validation(
                "clipboard content_hash mismatch".into(),
            ));
        }

        {
            let mut guard = self.last_remote_applied.lock().expect("clipboard mutex poisoned");
            if let Some(prev) = guard.as_ref() {
                if prev.content_hash == computed_hash
                    && prev.applied_at.elapsed() < Duration::from_secs(2)
                {
                    return Ok(false);
                }
            }
            *guard = Some(RemoteAppliedEntry {
                content_hash: computed_hash.clone(),
                applied_at: Instant::now(),
            });
        }
        *self.last_seen_local_hash.lock().expect("clipboard mutex poisoned") = Some(computed_hash);

        self.adapter.write_text(&payload.text).await?;
        Ok(true)
    }

    /// Prepare an outbound `ClipboardUpdatePayload` if `text` is permitted and is NOT an echo
    /// of a recent remote update.
    pub fn prepare_outbound(
        &self,
        text: &str,
        max_bytes: usize,
        origin: &str,
        dedupe_with_last_local: bool,
    ) -> Result<Option<ClipboardUpdatePayload>, CoreError> {
        if text.is_empty() {
            return Ok(None);
        }
        if text.len() > max_bytes.min(MAX_CLIPBOARD_TEXT_BYTES) {
            return Err(CoreError::Validation(format!(
                "clipboard text length {} exceeds configured limit {}",
                text.len(),
                max_bytes
            )));
        }
        if is_sensitive_clipboard_text(text) {
            return Err(CoreError::PermissionDenied(
                "sensitive clipboard content excluded by default".into(),
            ));
        }

        let hash = clipboard_sha256(text);
        {
            let guard = self.last_remote_applied.lock().expect("clipboard mutex poisoned");
            if let Some(remote) = guard.as_ref() {
                if remote.content_hash == hash {
                    // Loop prevention: do not send back content we just received from a peer.
                    return Ok(None);
                }
            }
        }
        {
            let mut local = self.last_seen_local_hash.lock().expect("clipboard mutex poisoned");
            if dedupe_with_last_local && local.as_deref() == Some(hash.as_str()) {
                return Ok(None);
            }
            *local = Some(hash.clone());
        }

        *self.latest_outbound.lock().expect("clipboard mutex poisoned") =
            Some((text.to_owned(), hash.clone()));

        let payload = ClipboardUpdatePayload {
            event_id: uuid::Uuid::new_v4().to_string(),
            content_type: "text/plain".to_owned(),
            text: text.to_owned(),
            content_hash: hash,
            byte_len: text.len(),
            sensitive: false,
            source_origin: origin.to_owned(),
        };
        Ok(Some(payload))
    }

    pub fn queue_deferred(&self, device_id: &str, payload: ClipboardUpdatePayload) {
        self.deferred_for_device
            .lock()
            .expect("clipboard mutex poisoned")
            .insert(device_id.to_owned(), payload);
    }

    pub fn take_deferred(&self, device_id: &str) -> Option<ClipboardUpdatePayload> {
        self.deferred_for_device
            .lock()
            .expect("clipboard mutex poisoned")
            .remove(device_id)
    }

    pub fn latest_outbound_payload(&self, max_bytes: usize) -> Option<ClipboardUpdatePayload> {
        let guard = self.latest_outbound.lock().expect("clipboard mutex poisoned");
        let (text, hash) = guard.as_ref()?;
        if text.len() > max_bytes.min(MAX_CLIPBOARD_TEXT_BYTES) {
            return None;
        }
        Some(ClipboardUpdatePayload {
            event_id: uuid::Uuid::new_v4().to_string(),
            content_type: "text/plain".to_owned(),
            text: text.clone(),
            content_hash: hash.clone(),
            byte_len: text.len(),
            sensitive: false,
            source_origin: "sync_request".to_owned(),
        })
    }

    pub async fn poll_once(&self, max_bytes: usize) -> Result<Option<ClipboardUpdatePayload>, CoreError> {
        let Some((text, sensitive_hint)) = self.adapter.read_text().await? else {
            return Ok(None);
        };
        if sensitive_hint || text.is_empty() {
            return Ok(None);
        }
        self.prepare_outbound(&text, max_bytes, "clipboard_monitor", true)
    }

    pub fn timestamp_now() -> i64 {
        Utc::now().timestamp()
    }
}
