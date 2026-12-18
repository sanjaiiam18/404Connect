use std::process::Command;

use serde::{Deserialize, Serialize};

/// Snapshot of an active camera or screen mirror session on 404 Connect.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveMediaStream {
    pub stream_id: String,
    pub device_id: String,
    pub kind: String,
    pub active: bool,
    pub width: u16,
    pub height: u16,
    pub target_fps: u8,
    pub seq: u64,
    pub latency_ms: u64,
    pub measured_fps: f64,
    pub total_frames: u64,
    pub total_bytes: u64,
    pub started_at_unix: i64,
    #[serde(skip)]
    pub latest_jpeg: Vec<u8>,
}

/// Summary metadata exported over D-Bus without raw video bytes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamSessionSummary {
    pub stream_id: String,
    pub device_id: String,
    pub kind: String,
    pub active: bool,
    pub width: u16,
    pub height: u16,
    pub target_fps: u8,
    pub measured_fps: f64,
    pub latency_ms: u64,
    pub seq: u64,
}

/// Tracks explicitly consented time-bounded remote input sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteInputSession {
    pub session_id: String,
    pub device_id: String,
    pub active: bool,
    pub expires_at_unix: i64,
    pub reason: String,
}

/// Result of inspecting local Linux PipeWire & V4L2 loopback webcam capabilities.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinuxCameraProbe {
    pub pipewire_available: bool,
    pub v4l2_devices: Vec<String>,
}

/// Inspect available `/dev/video*` V4L2 nodes and PipeWire runtime without hardcoding distro paths.
pub fn probe_linux_camera_capabilities() -> LinuxCameraProbe {
    let mut v4l2_devices = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/dev") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("video") {
                v4l2_devices.push(format!("/dev/{name}"));
            }
        }
        v4l2_devices.sort();
    }
    let pipewire_available = Command::new("pipewire")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    LinuxCameraProbe {
        pipewire_available,
        v4l2_devices,
    }
}
