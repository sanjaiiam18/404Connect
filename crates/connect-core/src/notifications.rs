use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::Utc;
use connect_protocol::{NotificationCreatedPayload, NotificationDismissPayload};
use connect_security::sha256_hex;
use tokio::time;
use tracing::debug;
use zbus::zvariant::Value as ZValue;

use crate::error::CoreError;
use crate::sync_store::{NotificationRecord, SyncPreferencesRecord, SyncStore};

#[async_trait]
pub trait NotificationPresenter: Send + Sync {
    async fn show(
        &self,
        app_name: &str,
        title: &str,
        body: &str,
        icon_path: Option<&str>,
        replaces_id: u32,
    ) -> Result<u32, CoreError>;

    async fn close(&self, desktop_id: u32) -> Result<(), CoreError>;
}

/// In-memory notification presenter for headless unit and integration tests.
#[derive(Debug, Default)]
pub struct MemoryNotificationPresenter {
    next_id: Mutex<u32>,
    shown: Mutex<HashMap<u32, (String, String, String, Option<String>)>>,
    closed: Mutex<Vec<u32>>,
}

impl MemoryNotificationPresenter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn shown_count(&self) -> usize {
        self.shown.lock().expect("notif mutex poisoned").len()
    }

    pub fn closed_ids(&self) -> Vec<u32> {
        self.closed.lock().expect("notif mutex poisoned").clone()
    }
}

#[async_trait]
impl NotificationPresenter for MemoryNotificationPresenter {
    async fn show(
        &self,
        app_name: &str,
        title: &str,
        body: &str,
        icon_path: Option<&str>,
        replaces_id: u32,
    ) -> Result<u32, CoreError> {
        let id = if replaces_id != 0 {
            replaces_id
        } else {
            let mut next = self.next_id.lock().expect("notif mutex poisoned");
            *next += 1;
            *next
        };
        self.shown.lock().expect("notif mutex poisoned").insert(
            id,
            (
                app_name.to_owned(),
                title.to_owned(),
                body.to_owned(),
                icon_path.map(str::to_owned),
            ),
        );
        Ok(id)
    }

    async fn close(&self, desktop_id: u32) -> Result<(), CoreError> {
        self.shown.lock().expect("notif mutex poisoned").remove(&desktop_id);
        self.closed
            .lock()
            .expect("notif mutex poisoned")
            .push(desktop_id);
        Ok(())
    }
}

/// Desktop D-Bus notification presenter (`org.freedesktop.Notifications`, KDE Plasma compatible).
pub struct DbusNotificationPresenter;

#[async_trait]
impl NotificationPresenter for DbusNotificationPresenter {
    async fn show(
        &self,
        app_name: &str,
        title: &str,
        body: &str,
        icon_path: Option<&str>,
        replaces_id: u32,
    ) -> Result<u32, CoreError> {
        let Ok(Ok(conn)) =
            time::timeout(Duration::from_millis(800), zbus::Connection::session()).await
        else {
            return Ok(0);
        };
        let Ok(Ok(proxy)) = time::timeout(
            Duration::from_millis(800),
            zbus::Proxy::new(
                &conn,
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
            ),
        )
        .await
        else {
            return Ok(0);
        };

        let actions: Vec<&str> = Vec::new();
        let mut hints: HashMap<&str, ZValue<'_>> = HashMap::new();
        hints.insert("desktop-entry", ZValue::from("404-connect"));
        let icon = icon_path.unwrap_or("smartphone");

        let res = time::timeout(
            Duration::from_millis(1200),
            proxy.call::<_, _, u32>(
                "Notify",
                &(
                    app_name,
                    replaces_id,
                    icon,
                    title,
                    body,
                    actions,
                    hints,
                    5000i32,
                ),
            ),
        )
        .await;

        match res {
            Ok(Ok(id)) => Ok(id),
            Ok(Err(e)) => {
                debug!("org.freedesktop.Notifications.Notify failed: {e}");
                Ok(0)
            }
            Err(_) => {
                debug!("org.freedesktop.Notifications.Notify timed out");
                Ok(0)
            }
        }
    }

    async fn close(&self, desktop_id: u32) -> Result<(), CoreError> {
        if desktop_id == 0 {
            return Ok(());
        }
        let Ok(Ok(conn)) =
            time::timeout(Duration::from_millis(800), zbus::Connection::session()).await
        else {
            return Ok(());
        };
        let Ok(Ok(proxy)) = time::timeout(
            Duration::from_millis(800),
            zbus::Proxy::new(
                &conn,
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
            ),
        )
        .await
        else {
            return Ok(());
        };
        let _ = time::timeout(
            Duration::from_millis(800),
            proxy.call::<_, _, ()>("CloseNotification", &(desktop_id,)),
        )
        .await;
        Ok(())
    }
}

pub struct NotificationSyncService {
    store: Arc<SyncStore>,
    presenter: Arc<dyn NotificationPresenter>,
    icon_cache_dir: PathBuf,
}

impl NotificationSyncService {
    pub fn new(
        store: Arc<SyncStore>,
        presenter: Arc<dyn NotificationPresenter>,
        icon_cache_dir: PathBuf,
    ) -> Self {
        Self {
            store,
            presenter,
            icon_cache_dir,
        }
    }

    pub async fn handle_created(
        &self,
        device_id: &str,
        payload: &NotificationCreatedPayload,
        prefs: &SyncPreferencesRecord,
    ) -> Result<(NotificationRecord, bool /*accepted*/), CoreError> {
        payload.validate()?;

        if !prefs.notifications_enabled {
            return Err(CoreError::PermissionDenied(
                "notification sync disabled for device".into(),
            ));
        }

        if prefs
            .blocked_packages
            .iter()
            .any(|pkg| pkg == &payload.package_name)
        {
            return Err(CoreError::PermissionDenied(format!(
                "notifications from package '{}' are blocked",
                payload.package_name
            )));
        }

        let redact = payload.is_sensitive || payload.privacy_redacted || !prefs.notification_show_body;
        let visible_body = if redact {
            "Notification content hidden by privacy settings".to_owned()
        } else {
            payload.body.clone().unwrap_or_default()
        };

        let existing = self
            .store
            .get_notification(device_id, &payload.notification_id)?;
        let replaces_id = existing.as_ref().and_then(|r| r.desktop_id).unwrap_or(0);

        // Deduplicate identical already-active notifications.
        if let Some(prev) = &existing {
            if !prev.dismissed
                && prev.title == payload.title
                && prev.body_preview.as_deref() == (if redact { None } else { payload.body.as_deref() })
                && prev.posted_at == payload.posted_at
            {
                return Ok((prev.clone(), false));
            }
        }

        let icon_path = payload
            .icon_base64
            .as_deref()
            .and_then(|b64| self.cache_icon(&payload.package_name, b64));

        let desktop_id = self
            .presenter
            .show(
                &payload.app_name,
                &payload.title,
                &visible_body,
                icon_path.as_deref(),
                replaces_id,
            )
            .await?;

        let now = Utc::now().timestamp();
        let rec = NotificationRecord {
            notification_id: payload.notification_id.clone(),
            device_id: device_id.to_owned(),
            app_name: payload.app_name.clone(),
            package_name: payload.package_name.clone(),
            title: payload.title.clone(),
            body_preview: if redact {
                None
            } else {
                payload.body.clone()
            },
            desktop_id: if desktop_id > 0 { Some(desktop_id) } else { existing.and_then(|e| e.desktop_id) },
            dismissed: false,
            privacy_redacted: redact,
            posted_at: payload.posted_at,
            updated_at: now,
        };
        self.store.upsert_notification(&rec)?;
        Ok((rec, true))
    }

    pub async fn handle_remote_dismiss(
        &self,
        device_id: &str,
        payload: &NotificationDismissPayload,
    ) -> Result<Option<NotificationRecord>, CoreError> {
        let prev = self
            .store
            .mark_notification_dismissed(device_id, &payload.notification_id)?;
        if let Some(rec) = &prev {
            if let Some(desk_id) = rec.desktop_id {
                let _ = self.presenter.close(desk_id).await;
            }
        }
        Ok(prev)
    }

    pub async fn dismiss_locally(
        &self,
        device_id: &str,
        notification_id: &str,
    ) -> Result<Option<NotificationRecord>, CoreError> {
        let prev = self
            .store
            .mark_notification_dismissed(device_id, notification_id)?;
        if let Some(rec) = &prev {
            if let Some(desk_id) = rec.desktop_id {
                let _ = self.presenter.close(desk_id).await;
            }
        }
        Ok(prev)
    }

    pub fn expire_old(&self, max_age_secs: i64) -> Result<usize, CoreError> {
        self.store.expire_notifications(max_age_secs)
    }

    fn cache_icon(&self, package_name: &str, icon_b64: &str) -> Option<String> {
        let bytes = B64.decode(icon_b64.as_bytes()).ok()?;
        if bytes.is_empty() || bytes.len() > 24 * 1024 {
            return None;
        }
        fs::create_dir_all(&self.icon_cache_dir).ok()?;
        let hash = sha256_hex(package_name.as_bytes());
        let path = self.icon_cache_dir.join(format!("{}.png", &hash[..24]));
        fs::write(&path, bytes).ok()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Some(path.display().to_string())
    }
}
