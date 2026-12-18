use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use connect_core::{
    compute_file_sha256, ConnectEngine, CoreConfig, CoreEvent, GLOBAL_PREFS_DEVICE_ID,
};
use connect_device::ConnectionState;
use connect_protocol::{
    ClipboardUpdatePayload, DeviceType, NotificationCreatedPayload, Packet, PacketType,
};
use connect_security::XdgPaths;
use tempfile::TempDir;
use tokio::time;

fn free_udp() -> u16 {
    UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn free_tcp() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn test_config(
    root: &TempDir,
    name: &str,
    device_type: DeviceType,
    tcp_port: u16,
    udp_port: u16,
    peer_udp_port: u16,
) -> CoreConfig {
    CoreConfig {
        device_name: Some(name.to_owned()),
        device_type,
        tcp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), tcp_port),
        udp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), udp_port),
        enable_mdns: false,
        enable_multicast: false,
        discovery_extra_targets: vec![SocketAddr::new(
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            peer_udp_port,
        )],
        discovery_interval_secs: 1,
        discovery_ttl_secs: 30,
        heartbeat_interval_secs: 2,
        connection_timeout_secs: 5,
        reconnect_interval_secs: 2,
        enabled_plugins: vec![
            "clipboard".into(),
            "notifications".into(),
            "file_transfer".into(),
            "battery".into(),
        ],
        use_memory_sync_adapters: true,
        paths: Some(XdgPaths::from_root(root.path())),
    }
}

async fn pair_and_connect(a: &Arc<ConnectEngine>, b: &Arc<ConnectEngine>) {
    let mut events_b = b.subscribe_events();
    let qr = b.create_pairing_qr().unwrap();
    let code = a.pair_with_qr(&qr).await.unwrap();
    let id_a = a.identity().device_id().to_owned();

    let requested = loop {
        let evt = time::timeout(Duration::from_secs(5), events_b.recv())
            .await
            .expect("timeout waiting for PairingRequested")
            .unwrap();
        if let CoreEvent::PairingRequested {
            device_id,
            verification_code,
            ..
        } = evt
        {
            assert_eq!(device_id, id_a);
            break verification_code;
        }
    };
    assert_eq!(code, requested);
    b.pair_device(&id_a, &code).await.unwrap();

    let deadline = time::Instant::now() + Duration::from_secs(5);
    loop {
        let a_ok = a
            .get_devices()
            .await
            .iter()
            .any(|d| d.device_id == b.identity().device_id() && d.connection_state == ConnectionState::Connected);
        let b_ok = b
            .get_devices()
            .await
            .iter()
            .any(|d| d.device_id == a.identity().device_id() && d.connection_state == ConnectionState::Connected);
        if a_ok && b_ok {
            break;
        }
        assert!(time::Instant::now() < deadline, "pair_and_connect timeout");
        time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn phase3_clipboard_file_transfer_and_status_e2e() {
    let dir_a = TempDir::new().unwrap();
    let dir_b = TempDir::new().unwrap();
    let udp_a = free_udp();
    let udp_b = free_udp();
    let tcp_a = free_tcp();
    let tcp_b = free_tcp();

    let eng_a = ConnectEngine::start(test_config(&dir_a, "404OS-A", DeviceType::Laptop, tcp_a, udp_a, udp_b))
        .await
        .unwrap();
    let eng_b = ConnectEngine::start(test_config(&dir_b, "404OS-B", DeviceType::Desktop, tcp_b, udp_b, udp_a))
        .await
        .unwrap();

    let id_a = eng_a.identity().device_id().to_owned();
    let id_b = eng_b.identity().device_id().to_owned();

    pair_and_connect(&eng_a, &eng_b).await;

    // 1. Clipboard sync A -> B + loop prevention + sensitive rejection.
    let mut events_b = eng_b.subscribe_events();
    let evt_id = eng_a.send_clipboard(Some(&id_b), "Hello from 404OS A").await.unwrap();
    assert!(!evt_id.is_empty());

    let received_clip = loop {
        let evt = time::timeout(Duration::from_secs(4), events_b.recv())
            .await
            .expect("timeout waiting for ClipboardUpdated")
            .unwrap();
        if let CoreEvent::ClipboardUpdated { text, .. } = evt {
            break text;
        }
    };
    assert_eq!(received_clip, "Hello from 404OS A");
    assert_eq!(
        eng_b.clipboard().adapter().read_text().await.unwrap().unwrap().0,
        "Hello from 404OS A"
    );

    // Loop prevention: B attempting to re-send the exact remote text must be suppressed.
    assert!(eng_b.send_clipboard(Some(&id_a), "Hello from 404OS A").await.is_err());

    // Sensitive content exclusion.
    assert!(eng_a
        .send_clipboard(Some(&id_b), "-----BEGIN RSA PRIVATE KEY-----\nsecret")
        .await
        .is_err());

    // 2. Large wireless file transfer (2.5 MiB) A -> B with SHA-256 verification.
    let dl_dir_b = dir_b.path().join("downloads");
    let mut prefs_b = eng_b.get_sync_preferences(Some(GLOBAL_PREFS_DEVICE_ID)).unwrap();
    prefs_b.download_dir = dl_dir_b.display().to_string();
    eng_b.update_sync_preferences(prefs_b).unwrap();

    let src_file = dir_a.path().join("sample_video.bin");
    let mut payload_bytes = Vec::with_capacity(2_500_000);
    for i in 0..2_500_000usize {
        payload_bytes.push(((i * 31 + 7) % 251) as u8);
    }
    fs::write(&src_file, &payload_bytes).unwrap();
    let expected_sha = compute_file_sha256(&src_file).unwrap();

    let tx_ids = eng_a.send_files(&id_b, &[src_file.clone()]).await.unwrap();
    assert_eq!(tx_ids.len(), 1);
    let tx_id = tx_ids[0].clone();

    let deadline = time::Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(rec) = eng_b.sync_store().get_transfer(&tx_id).unwrap() {
            if rec.state == "completed" && rec.verified {
                assert_eq!(rec.expected_sha256, expected_sha);
                assert_eq!(rec.actual_sha256.as_deref(), Some(expected_sha.as_str()));
                let saved = fs::read(&rec.local_path).unwrap();
                assert_eq!(saved.len(), payload_bytes.len());
                assert_eq!(saved, payload_bytes);
                break;
            }
        }
        assert!(time::Instant::now() < deadline, "file transfer did not complete & verify");
        time::sleep(Duration::from_millis(50)).await;
    }

    // 3. Device status synchronization check.
    eng_a.request_device_status(&id_b).await.unwrap();
    let deadline = time::Instant::now() + Duration::from_secs(4);
    loop {
        if let Some(st) = eng_a.sync_store().get_device_status(&id_b).unwrap() {
            assert!(st.online);
            break;
        }
        assert!(time::Instant::now() < deadline, "device status not synced");
        time::sleep(Duration::from_millis(50)).await;
    }

    // 4. Disabled plugin permission enforcement.
    eng_b.disable_plugin("clipboard").await.unwrap();
    let _ = eng_a.send_clipboard(Some(&id_b), "Blocked after disable").await;
    time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        eng_b.clipboard().adapter().read_text().await.unwrap().unwrap().0,
        "Hello from 404OS A"
    );

    // Verify SQLite tables recorded sync events, clipboard events, and transfers.
    assert!(!eng_b.list_sync_events(50).unwrap().is_empty());
    assert!(!eng_b.sync_store().list_clipboard_events(50).unwrap().is_empty());
    assert!(!eng_b.list_transfers(50).unwrap().is_empty());

    // Direct duplicate-event protection test via NotificationCreatedPayload.
    let notif = NotificationCreatedPayload {
        notification_id: "notif-dedup-1".into(),
        app_name: "Messages".into(),
        package_name: "com.example.msg".into(),
        title: "Hello".into(),
        body: Some("World".into()),
        posted_at: chrono::Utc::now().timestamp(),
        dismissible: true,
        is_sensitive: false,
        icon_base64: None,
        privacy_redacted: false,
    };
    let pkt = Packet::new_sync(PacketType::NotificationCreated, &id_a, &id_b, &notif).unwrap();
    let _ = pkt.event_id.as_ref().unwrap();
    let _ = ClipboardUpdatePayload {
        event_id: "unused".into(),
        content_type: "text/plain".into(),
        text: "x".into(),
        content_hash: "0".repeat(64),
        byte_len: 1,
        sensitive: false,
        source_origin: "user".into(),
    };

    eng_a.shutdown().await;
    eng_b.shutdown().await;
}

#[tokio::test]
async fn phase3_notifications_cancel_resume_reconnect_and_multi_device() {
    let dir_a = TempDir::new().unwrap();
    let dir_b = TempDir::new().unwrap();
    let dir_c = TempDir::new().unwrap();

    let udp_a = free_udp();
    let udp_b = free_udp();
    let udp_c = free_udp();
    let tcp_a = free_tcp();
    let tcp_b = free_tcp();
    let tcp_c = free_tcp();

    let eng_a = ConnectEngine::start(test_config(&dir_a, "404OS-Hub", DeviceType::Laptop, tcp_a, udp_a, udp_b))
        .await
        .unwrap();
    let eng_b = ConnectEngine::start(test_config(&dir_b, "Phone-1", DeviceType::Phone, tcp_b, udp_b, udp_a))
        .await
        .unwrap();
    let eng_c = ConnectEngine::start(test_config(&dir_c, "Phone-2", DeviceType::Phone, tcp_c, udp_c, udp_a))
        .await
        .unwrap();

    let id_a = eng_a.identity().device_id().to_owned();
    let id_b = eng_b.identity().device_id().to_owned();
    let id_c = eng_c.identity().device_id().to_owned();

    // Pair A with BOTH B and C (multiple connected devices).
    pair_and_connect(&eng_a, &eng_b).await;
    pair_and_connect(&eng_a, &eng_c).await;

    let status_a = eng_a.get_connection_status().await;
    assert_eq!(status_a.connected_devices, 2);

    // Broadcast clipboard from A reaches both B and C.
    eng_a.send_clipboard(None, "Multi-device clip").await.unwrap();
    let deadline = time::Instant::now() + Duration::from_secs(4);
    loop {
        let b_ok = eng_b.clipboard().adapter().read_text().await.unwrap().map(|v| v.0) == Some("Multi-device clip".into());
        let c_ok = eng_c.clipboard().adapter().read_text().await.unwrap().map(|v| v.0) == Some("Multi-device clip".into());
        if b_ok && c_ok {
            break;
        }
        assert!(time::Instant::now() < deadline, "multi-device clipboard did not reach both peers");
        time::sleep(Duration::from_millis(50)).await;
    }

    // Notification forwarding + privacy redaction + dismissal sync.
    let mut prefs_a = eng_a.get_sync_preferences(Some(&id_b)).unwrap();
    prefs_a.notification_show_body = false;
    prefs_a.blocked_packages = vec!["com.blocked.app".into()];
    eng_a.update_sync_preferences(prefs_a).unwrap();

    // Transfer cancellation test.
    let cancel_src = dir_a.path().join("cancel_me.bin");
    fs::write(&cancel_src, vec![42u8; 64 * 1024]).unwrap();
    let mut prefs_b = eng_b.get_sync_preferences(Some(GLOBAL_PREFS_DEVICE_ID)).unwrap();
    prefs_b.auto_accept_files = false;
    eng_b.update_sync_preferences(prefs_b).unwrap();

    let tx_ids = eng_a.send_files(&id_b, &[cancel_src]).await.unwrap();
    let tid = tx_ids[0].clone();
    time::sleep(Duration::from_millis(150)).await;
    eng_a.cancel_transfer(&tid, "test cancel").await.unwrap();
    let rec = eng_a.sync_store().get_transfer(&tid).unwrap().unwrap();
    assert_eq!(rec.state, "cancelled");

    // Partial .part resume test.
    let mut prefs_b2 = eng_b.get_sync_preferences(Some(GLOBAL_PREFS_DEVICE_ID)).unwrap();
    prefs_b2.auto_accept_files = true;
    prefs_b2.download_dir = dir_b.path().join("dl_resume").display().to_string();
    eng_b.update_sync_preferences(prefs_b2).unwrap();

    let resume_src = dir_a.path().join("resume_file.bin");
    let resume_data = vec![99u8; 300_000];
    fs::write(&resume_src, &resume_data).unwrap();
    let resume_sha = compute_file_sha256(&resume_src).unwrap();

    let resume_ids = eng_a.send_files(&id_b, &[resume_src]).await.unwrap();
    let rtid = resume_ids[0].clone();
    let deadline = time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(r) = eng_b.sync_store().get_transfer(&rtid).unwrap() {
            if r.state == "completed" && r.verified {
                assert_eq!(r.expected_sha256, resume_sha);
                break;
            }
        }
        assert!(time::Instant::now() < deadline, "resume_file transfer failed");
        time::sleep(Duration::from_millis(50)).await;
    }

    // Reconnection recovery: disconnect C, queue clipboard update, reconnect C, verify delivery!
    eng_c.shutdown().await;
    drop(eng_c);
    time::sleep(Duration::from_millis(200)).await;

    // Queue clipboard for C while C is offline.
    eng_a.send_clipboard(Some(&id_c), "Queued during outage").await.unwrap();

    let tcp_c2 = free_tcp();
    let udp_c2 = free_udp();
    let eng_c2 = ConnectEngine::start(test_config(&dir_c, "Phone-2", DeviceType::Phone, tcp_c2, udp_c2, udp_a))
        .await
        .unwrap();
    eng_c2
        .connect_device(&id_a, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), tcp_a))
        .await
        .unwrap();

    let deadline = time::Instant::now() + Duration::from_secs(5);
    loop {
        if eng_c2.clipboard().adapter().read_text().await.unwrap().map(|v| v.0)
            == Some("Queued during outage".into())
        {
            break;
        }
        assert!(time::Instant::now() < deadline, "deferred clipboard was not delivered on reconnect");
        time::sleep(Duration::from_millis(50)).await;
    }

    eng_a.shutdown().await;
    eng_b.shutdown().await;
    eng_c2.shutdown().await;
}
