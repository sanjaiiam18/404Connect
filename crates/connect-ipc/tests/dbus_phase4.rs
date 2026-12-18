use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use connect_core::{ConnectEngine, CoreConfig, CoreEvent};
use connect_device::ConnectionState;
use connect_ipc::{
    start_dbus_service, DbusDeviceInfo, DbusMediaState, DbusTransferInfo, DBUS_MANAGER_INTERFACE,
    DBUS_OBJECT_PATH,
};
use connect_protocol::{DeviceType, MediaMetadataPayload};
use connect_security::XdgPaths;
use tempfile::TempDir;
use tokio::sync::watch;
use tokio::time;
use uuid::Uuid;

fn free_udp_port() -> u16 {
    let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    sock.local_addr().unwrap().port()
}

fn free_tcp_port() -> u16 {
    let sock = TcpListener::bind("127.0.0.1:0").unwrap();
    sock.local_addr().unwrap().port()
}

fn test_cfg(root: &TempDir, name: &str, device_type: DeviceType, tcp: u16, udp: u16, extras: Vec<SocketAddr>) -> CoreConfig {
    CoreConfig {
        device_name: Some(name.into()),
        device_type,
        tcp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), tcp),
        udp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), udp),
        enable_mdns: false,
        enable_multicast: false,
        discovery_extra_targets: extras,
        discovery_interval_secs: 1,
        discovery_ttl_secs: 30,
        heartbeat_interval_secs: 2,
        connection_timeout_secs: 5,
        reconnect_interval_secs: 2,
        enabled_plugins: vec![
            "clipboard".into(),
            "file_transfer".into(),
            "notifications".into(),
            "battery".into(),
            "media".into(),
        ],
        use_memory_sync_adapters: true,
        paths: Some(XdgPaths::from_root(root.path())),
    }
}

async fn wait_connected(engine: &Arc<ConnectEngine>, target_id: &str) {
    let deadline = time::Instant::now() + Duration::from_secs(6);
    while time::Instant::now() < deadline {
        if let Some(d) = engine.get_devices().await.into_iter().find(|d| d.device_id == target_id) {
            if d.paired && d.connection_state == ConnectionState::Connected {
                return;
            }
        }
        engine.trigger_discovery();
        time::sleep(Duration::from_millis(80)).await;
    }
    panic!("timed out waiting for connected paired state with {target_id}");
}

#[tokio::test]
async fn phase4_dbus_multi_device_media_disconnect_errors_and_restart() {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("skipping Phase 4 D-Bus integration test: DBUS_SESSION_BUS_ADDRESS not set");
        return;
    }

    let dir_laptop = TempDir::new().unwrap();
    let dir_phone_a = TempDir::new().unwrap();
    let dir_phone_b = TempDir::new().unwrap();

    let udp_l = free_udp_port();
    let tcp_l = free_tcp_port();
    let udp_a = free_udp_port();
    let tcp_a = free_tcp_port();
    let udp_b = free_udp_port();
    let tcp_b = free_tcp_port();

    let laptop = ConnectEngine::start(test_cfg(
        &dir_laptop,
        "404os-laptop",
        DeviceType::Laptop,
        tcp_l,
        udp_l,
        vec![
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), udp_a),
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), udp_b),
        ],
    ))
    .await
    .unwrap();

    let phone_a = ConnectEngine::start(test_cfg(
        &dir_phone_a,
        "android-pixel",
        DeviceType::Phone,
        tcp_a,
        udp_a,
        vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), udp_l)],
    ))
    .await
    .unwrap();

    let phone_b = ConnectEngine::start(test_cfg(
        &dir_phone_b,
        "android-tablet",
        DeviceType::Tablet,
        tcp_b,
        udp_b,
        vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), udp_l)],
    ))
    .await
    .unwrap();

    let laptop_id = laptop.identity().device_id().to_owned();
    let id_a = phone_a.identity().device_id().to_owned();
    let id_b = phone_b.identity().device_id().to_owned();

    async fn approve_with_retry(phone: &Arc<ConnectEngine>, peer_id: &str, code: &str) {
        let deadline = time::Instant::now() + Duration::from_secs(4);
        loop {
            match phone.pair_device(peer_id, code).await {
                Ok(_) => return,
                Err(_) if time::Instant::now() < deadline => time::sleep(Duration::from_millis(50)).await,
                Err(e) => panic!("pair_device failed: {e}"),
            }
        }
    }

    let qr_a = phone_a.create_pairing_qr().unwrap();
    let code_a = laptop.pair_with_qr(&qr_a).await.unwrap();
    approve_with_retry(&phone_a, &laptop_id, &code_a).await;

    let qr_b = phone_b.create_pairing_qr().unwrap();
    let code_b = laptop.pair_with_qr(&qr_b).await.unwrap();
    approve_with_retry(&phone_b, &laptop_id, &code_b).await;

    wait_connected(&laptop, &id_a).await;
    wait_connected(&laptop, &id_b).await;

    let (sd_tx, sd_rx) = watch::channel(false);
    let bus_name = format!("org._404OS.Connect.Phase4_{}", Uuid::new_v4().simple());
    let _svc = start_dbus_service(laptop.clone(), &bus_name, sd_rx)
        .await
        .unwrap();

    let conn = zbus::Connection::session().await.unwrap();
    let proxy = zbus::Proxy::new(&conn, bus_name.as_str(), DBUS_OBJECT_PATH, DBUS_MANAGER_INTERFACE)
        .await
        .unwrap();

    // 1. Multiple paired devices visible via D-Bus
    let devs: Vec<DbusDeviceInfo> = proxy.call("GetDevices", &()).await.unwrap();
    assert!(devs.iter().any(|d| d.device_id == id_a && d.connection_state.eq_ignore_ascii_case("connected")));
    assert!(devs.iter().any(|d| d.device_id == id_b && d.connection_state.eq_ignore_ascii_case("connected")));

    // 2. Conditional media gating: initially unsupported -> SendMediaControl fails
    let initial_media: DbusMediaState = proxy.call("GetMediaState", &(id_a.as_str(),)).await.unwrap();
    assert!(!initial_media.supported);
    let unsupported_res: zbus::Result<()> = proxy.call("SendMediaControl", &(id_a.as_str(), "play")).await;
    assert!(unsupported_res.is_err(), "cannot send media control before Android advertises support");

    // 3. Phone A publishes active media session over real mTLS connection
    let mut laptop_rx = laptop.subscribe_events();
    phone_a
        .publish_media_state(
            &laptop_id,
            &MediaMetadataPayload {
                supported: true,
                player_name: Some("Spotify".into()),
                title: Some("Cyberpunk Radio".into()),
                artist: Some("404 Synth".into()),
                album: Some("Phase 4".into()),
                playback_state: "playing".into(),
                position_ms: 12_000,
                duration_ms: 180_000,
                can_play: false,
                can_pause: true,
                can_next: true,
                can_previous: false,
                ..MediaMetadataPayload::default()
            },
        )
        .await
        .unwrap();

    let deadline = time::Instant::now() + Duration::from_secs(4);
    let mut got_media = false;
    while time::Instant::now() < deadline {
        if let Ok(CoreEvent::MediaStateUpdated { device_id, state }) =
            time::timeout(Duration::from_millis(200), laptop_rx.recv()).await.unwrap_or(Err(tokio::sync::broadcast::error::RecvError::Closed))
        {
            if device_id == id_a && state.supported {
                got_media = true;
                break;
            }
        }
    }
    assert!(got_media, "laptop daemon did not receive MediaMetadata event");

    let media_a: DbusMediaState = proxy.call("GetMediaState", &(id_a.as_str(),)).await.unwrap();
    assert!(media_a.supported);
    assert_eq!(media_a.title, "Cyberpunk Radio");
    assert!(media_a.can_pause);
    assert!(!media_a.can_previous);

    // Allowed action ("pause") succeeds; unsupported action ("previous") is rejected!
    let _: () = proxy.call("SendMediaControl", &(id_a.as_str(), "pause")).await.unwrap();
    let prev_err: zbus::Result<()> = proxy.call("SendMediaControl", &(id_a.as_str(), "previous")).await;
    assert!(prev_err.is_err());

    // 4. Failed / invalid path transfer over D-Bus fails cleanly without panicking
    let bad_ft: zbus::Result<Vec<String>> = proxy
        .call("SendFiles", &(id_a.as_str(), vec!["/nonexistent/404connect-missing.bin"]))
        .await;
    assert!(bad_ft.is_err());
    let transfers: Vec<DbusTransferInfo> = proxy.call("ListTransfers", &(20u32,)).await.unwrap();
    assert!(transfers.is_empty());

    // 5. DisconnectDevice over D-Bus clears transient media state; live control fails cleanly, clipboard queues
    let _: () = proxy.call("DisconnectDevice", &(id_a.as_str(),)).await.unwrap();
    time::sleep(Duration::from_millis(150)).await;
    let cleared: DbusMediaState = proxy.call("GetMediaState", &(id_a.as_str(),)).await.unwrap();
    assert!(!cleared.supported);
    let media_req_err: zbus::Result<()> = proxy.call("RequestMediaState", &(id_a.as_str(),)).await;
    assert!(media_req_err.is_err());
    let queued_clip: zbus::Result<String> = proxy.call("PushClipboard", &(id_a.as_str(), "hello")).await;
    assert!(queued_clip.is_ok());

    // Reconnect via ConnectDevice
    let _: () = proxy.call("ConnectDevice", &(id_a.as_str(),)).await.unwrap();
    wait_connected(&laptop, &id_a).await;

    // 6. D-Bus service restart recovery on the same bus name
    let _ = sd_tx.send(true);
    drop(_svc);
    time::sleep(Duration::from_millis(150)).await;
    let (sd_tx2, sd_rx2) = watch::channel(false);
    let _svc2 = start_dbus_service(laptop.clone(), &bus_name, sd_rx2)
        .await
        .unwrap();
    let devs_after: Vec<DbusDeviceInfo> = proxy.call("GetDevices", &()).await.unwrap();
    assert!(devs_after.len() >= 2);

    let _ = sd_tx2.send(true);
    phone_a.shutdown().await;
    phone_b.shutdown().await;
    laptop.shutdown().await;
}
