use std::fs;
use std::path::Path;

use chrono::Utc;
use connect_protocol::DeviceStatusUpdatePayload;

/// Collects real Linux host battery, charging, device model, and Wi-Fi status
/// from `/sys/class/power_supply`, `/sys/class/dmi/id`, and `/proc/net/wireless`.
pub fn collect_local_device_status(active_plugins: Vec<String>) -> DeviceStatusUpdatePayload {
    let (battery_percent, charging) = read_battery_and_ac();
    let device_model = read_device_model();
    let (wifi_connected, signal_strength_dbm) = read_wifi_status();

    DeviceStatusUpdatePayload {
        online: true,
        battery_percent,
        charging,
        device_model,
        connection_state: "connected".to_owned(),
        last_sync_unix: Utc::now().timestamp(),
        wifi_connected,
        wifi_ssid: None,
        signal_strength_dbm,
        active_plugins,
    }
}

fn read_battery_and_ac() -> (Option<u8>, Option<bool>) {
    let ps_dir = Path::new("/sys/class/power_supply");
    let Ok(entries) = fs::read_dir(ps_dir) else {
        return (None, None);
    };

    let mut battery_pct: Option<u8> = None;
    let mut charging: Option<bool> = None;

    for entry in entries.flatten() {
        let path = entry.path();
        let kind = fs::read_to_string(path.join("type"))
            .unwrap_or_default()
            .trim()
            .to_owned();
        if kind == "Battery" && battery_pct.is_none() {
            if let Ok(cap) = fs::read_to_string(path.join("capacity")) {
                if let Ok(pct) = cap.trim().parse::<u8>() {
                    battery_pct = Some(pct.min(100));
                }
            }
            if let Ok(status) = fs::read_to_string(path.join("status")) {
                let s = status.trim();
                if s.eq_ignore_ascii_case("Charging") || s.eq_ignore_ascii_case("Full") {
                    charging = Some(true);
                } else if s.eq_ignore_ascii_case("Discharging") {
                    charging = Some(false);
                }
            }
        } else if kind == "Mains" && charging.is_none() {
            if let Ok(online) = fs::read_to_string(path.join("online")) {
                if online.trim() == "1" {
                    charging = Some(true);
                }
            }
        }
    }

    (battery_pct, charging)
}

fn read_device_model() -> Option<String> {
    let product = fs::read_to_string("/sys/class/dmi/id/product_name")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && s != "System Product Name" && s != "To Be Filled By O.E.M.");
    if product.is_some() {
        return product;
    }
    fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn read_wifi_status() -> (Option<bool>, Option<i32>) {
    if let Ok(raw) = fs::read_to_string("/proc/net/wireless") {
        for line in raw.lines().skip(2) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let level_str = parts[3].trim_end_matches('.');
                if let Ok(level) = level_str.parse::<f32>() {
                    let dbm = level.round() as i32;
                    return (Some(true), Some(dbm));
                }
            }
        }
    }

    if let Ok(entries) = fs::read_dir("/sys/class/net") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("wl") {
                if let Ok(state) = fs::read_to_string(entry.path().join("operstate")) {
                    return (Some(state.trim() == "up"), None);
                }
            }
        }
    }

    (None, None)
}
