use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use connect_core::{ConnectEngine, CoreConfig};
use connect_device::ConnectionState;
use connect_ipc::start_dbus_service;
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
        enabled_plugins: vec!["media".into()],
        use_memory_sync_adapters: true,
        paths: Some(XdgPaths::from_root(root.path())),
    }
}

async fn bus_has_owner(conn: &zbus::Connection, name: &str) -> bool {
    let dbus = zbus::fdo::DBusProxy::new(conn).await.unwrap();
    let owned: zbus::names::BusName = name.try_into().unwrap();
    dbus.name_has_owner(owned).await.unwrap_or(false)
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
    panic!("timed out waiting for connected paired state");
}

#[tokio::test]
async fn mpris_exposes_interface_only_when_supported_and_survives_daemon_restart() {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("skipping MPRIS e2e test: DBUS_SESSION_BUS_ADDRESS not set");
        return;
    }

    let dir_laptop = TempDir::new().unwrap();
    let dir_phone = TempDir::new().unwrap();
    let udp_l = free_udp_port();
    let tcp_l = free_tcp_port();
    let udp_p = free_udp_port();
    let tcp_p = free_tcp_port();

    let laptop = ConnectEngine::start(test_cfg(
        &dir_laptop,
        "404os-mpris-host",
        DeviceType::Laptop,
        tcp_l,
        udp_l,
        vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), udp_p)],
    ))
    .await
    .unwrap();

    let phone = ConnectEngine::start(test_cfg(
        &dir_phone,
        "android-mpris-phone",
        DeviceType::Phone,
        tcp_p,
        udp_p,
        vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), udp_l)],
    ))
    .await
    .unwrap();

    let laptop_id = laptop.identity().device_id().to_owned();
    let phone_id = phone.identity().device_id().to_owned();
    let qr = phone.create_pairing_qr().unwrap();
    let code = laptop.pair_with_qr(&qr).await.unwrap();
    let pair_deadline = time::Instant::now() + Duration::from_secs(4);
    loop {
        match phone.pair_device(&laptop_id, &code).await {
            Ok(_) => break,
            Err(_) if time::Instant::now() < pair_deadline => time::sleep(Duration::from_millis(50)).await,
            Err(e) => panic!("pair_device failed: {e}"),
        }
    }
    wait_connected(&laptop, &phone_id).await;

    let suffix = Uuid::new_v4().simple().to_string();
    let dbus_name = format!("org._404OS.Connect.MprisHost_{suffix}");
    let mpris_name = format!("org.mpris.MediaPlayer2._404ConnectTest_{suffix}");

    let (sd_tx, sd_rx) = watch::channel(false);
    let svc = start_dbus_service(laptop.clone(), &dbus_name, sd_rx).await.unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_404-connect-mpris"))
        .arg("--dbus-name")
        .arg(&dbus_name)
        .arg("--mpris-name")
        .arg(&mpris_name)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn 404-connect-mpris");

    let conn = zbus::Connection::session().await.unwrap();
    time::sleep(Duration::from_millis(300)).await;
    // Before media is supported on Android, MPRIS bus name MUST NOT be claimed.
    assert!(!bus_has_owner(&conn, &mpris_name).await);

    // Phone publishes active supported media session -> MPRIS bus name appears
    phone
        .publish_media_state(
            &laptop_id,
            &MediaMetadataPayload {
                supported: true,
                player_name: Some("YT Music".into()),
                title: Some("Signal Path".into()),
                artist: Some("Phase4".into()),
                album: None,
                playback_state: "playing".into(),
                position_ms: 0,
                duration_ms: 120_000,
                can_play: true,
                can_pause: true,
                can_next: true,
                can_previous: true,
                ..MediaMetadataPayload::default()
            },
        )
        .await
        .unwrap();

    let deadline = time::Instant::now() + Duration::from_secs(5);
    while time::Instant::now() < deadline && !bus_has_owner(&conn, &mpris_name).await {
        time::sleep(Duration::from_millis(100)).await;
    }
    assert!(bus_has_owner(&conn, &mpris_name).await, "MPRIS2 bus name was not published");

    // Verify D-Bus daemon disappearing releases the MPRIS2 name, and restarting republishes cleanly!
    let _ = sd_tx.send(true);
    drop(svc);
    let release_deadline = time::Instant::now() + Duration::from_secs(5);
    while time::Instant::now() < release_deadline && bus_has_owner(&conn, &mpris_name).await {
        time::sleep(Duration::from_millis(100)).await;
    }
    assert!(!bus_has_owner(&conn, &mpris_name).await, "MPRIS2 should unpublish when daemon disappears");

    let (sd_tx2, sd_rx2) = watch::channel(false);
    let _svc2 = start_dbus_service(laptop.clone(), &dbus_name, sd_rx2).await.unwrap();
    let repub_deadline = time::Instant::now() + Duration::from_secs(5);
    while time::Instant::now() < repub_deadline && !bus_has_owner(&conn, &mpris_name).await {
        time::sleep(Duration::from_millis(100)).await;
    }
    assert!(bus_has_owner(&conn, &mpris_name).await, "MPRIS2 did not recover after daemon restart");

    let _ = child.kill();
    let _ = child.wait();
    let _ = sd_tx2.send(true);
    phone.shutdown().await;
    laptop.shutdown().await;
}
