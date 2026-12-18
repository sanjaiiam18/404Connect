use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use connect_core::{ConnectEngine, CoreConfig, CoreEvent};
use connect_device::ConnectionState;
use connect_protocol::DeviceType;
use connect_security::XdgPaths;
use tempfile::TempDir;
use tokio::time;

fn free_udp_port() -> u16 {
    let sock = UdpSocket::bind("127.0.0.1:0").expect("bind ephemeral UDP port");
    sock.local_addr().unwrap().port()
}

fn free_tcp_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral TCP port");
    listener.local_addr().unwrap().port()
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
        enabled_plugins: vec!["clipboard".into(), "notifications".into()],
        use_memory_sync_adapters: true,
        paths: Some(XdgPaths::from_root(root.path())),
    }
}

async fn wait_for_discovery(engine: &Arc<ConnectEngine>, target_id: &str) {
    let deadline = time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(dev) = engine.get_devices().await.into_iter().find(|d| d.device_id == target_id) {
            if !dev.addresses.is_empty() {
                return;
            }
        }
        assert!(
            time::Instant::now() < deadline,
            "timed out waiting to discover {target_id}"
        );
        engine.trigger_discovery();
        time::sleep(Duration::from_millis(100)).await;
    }
}

async fn wait_for_connected(engine: &Arc<ConnectEngine>, target_id: &str) {
    let deadline = time::Instant::now() + Duration::from_secs(6);
    loop {
        if let Some(dev) = engine.get_devices().await.into_iter().find(|d| d.device_id == target_id) {
            if dev.connection_state == ConnectionState::Connected && dev.paired {
                return;
            }
        }
        assert!(
            time::Instant::now() < deadline,
            "timed out waiting for connected paired state with {target_id}"
        );
        time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn two_instances_discover_pair_survive_restart_and_revoke() {
    let dir_a = TempDir::new().unwrap();
    let dir_b = TempDir::new().unwrap();

    let udp_a = free_udp_port();
    let udp_b = free_udp_port();
    let tcp_a = free_tcp_port();
    let tcp_b = free_tcp_port();

    let eng_a = ConnectEngine::start(test_config(
        &dir_a,
        "404OS-Laptop",
        DeviceType::Laptop,
        tcp_a,
        udp_a,
        udp_b,
    ))
    .await
    .unwrap();
    let eng_b = ConnectEngine::start(test_config(
        &dir_b,
        "404OS-Peer",
        DeviceType::Desktop,
        tcp_b,
        udp_b,
        udp_a,
    ))
    .await
    .unwrap();

    let id_a = eng_a.identity().device_id().to_owned();
    let id_b = eng_b.identity().device_id().to_owned();
    let fp_a = eng_a.identity().cert_fingerprint().to_owned();
    let fp_b = eng_b.identity().cert_fingerprint().to_owned();
    assert_ne!(id_a, id_b);

    // 1. Both instances discover one another, and remain UNPAIRED.
    wait_for_discovery(&eng_a, &id_b).await;
    wait_for_discovery(&eng_b, &id_a).await;

    let dev_b_on_a = eng_a
        .get_devices()
        .await
        .into_iter()
        .find(|d| d.device_id == id_b)
        .unwrap();
    assert!(!dev_b_on_a.paired);
    assert_eq!(dev_b_on_a.connection_state, ConnectionState::Discovered);

    // 2. QR-based pairing with explicit approval & wrong-code rejection.
    let mut events_b = eng_b.subscribe_events();
    let qr_uri = eng_b.create_pairing_qr().unwrap();
    let sas_from_a = eng_a.pair_with_qr(&qr_uri).await.unwrap();

    let requested_code = loop {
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
    assert_eq!(sas_from_a, requested_code);

    // Reject wrong verification code!
    let wrong_res = eng_b.pair_device(&id_a, "000000").await;
    if requested_code != "000000" {
        assert!(wrong_res.is_err(), "wrong verification code must be rejected");
    }

    // Approve with matching verification code.
    eng_b.pair_device(&id_a, &requested_code).await.unwrap();

    wait_for_connected(&eng_a, &id_b).await;
    wait_for_connected(&eng_b, &id_a).await;

    let status_a = eng_a.get_connection_status().await;
    assert_eq!(status_a.paired_devices, 1);
    assert_eq!(status_a.connected_devices, 1);

    // 3. Restart both daemons and verify identity & pairing survive and auto-reconnect.
    eng_a.shutdown().await;
    eng_b.shutdown().await;
    drop(eng_a);
    drop(eng_b);
    time::sleep(Duration::from_millis(150)).await;

    let tcp_a2 = free_tcp_port();
    let tcp_b2 = free_tcp_port();
    let udp_a2 = free_udp_port();
    let udp_b2 = free_udp_port();

    let eng_a2 = ConnectEngine::start(test_config(
        &dir_a,
        "404OS-Laptop",
        DeviceType::Laptop,
        tcp_a2,
        udp_a2,
        udp_b2,
    ))
    .await
    .unwrap();
    let eng_b2 = ConnectEngine::start(test_config(
        &dir_b,
        "404OS-Peer",
        DeviceType::Desktop,
        tcp_b2,
        udp_b2,
        udp_a2,
    ))
    .await
    .unwrap();

    assert_eq!(eng_a2.identity().device_id(), id_a);
    assert_eq!(eng_a2.identity().cert_fingerprint(), fp_a);
    assert_eq!(eng_b2.identity().device_id(), id_b);
    assert_eq!(eng_b2.identity().cert_fingerprint(), fp_b);

    wait_for_connected(&eng_a2, &id_b).await;
    wait_for_connected(&eng_b2, &id_a).await;

    // 4. Revoke device B on A and verify B cannot reconnect as a trusted device.
    eng_a2.unpair_device(&id_b).await.unwrap();
    let revoked_record = eng_a2
        .get_devices()
        .await
        .into_iter()
        .find(|d| d.device_id == id_b)
        .unwrap();
    assert!(revoked_record.revoked);
    assert!(!revoked_record.paired);
    assert_eq!(revoked_record.connection_state, ConnectionState::Revoked);

    let a2_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), tcp_a2);
    // Wait briefly for B2 to process A2's disconnect notification before attempting reconnect.
    let deadline = time::Instant::now() + Duration::from_secs(3);
    loop {
        let state = eng_b2
            .get_devices()
            .await
            .into_iter()
            .find(|d| d.device_id == id_a)
            .map(|d| d.connection_state);
        if state != Some(ConnectionState::Connected) || time::Instant::now() >= deadline {
            break;
        }
        time::sleep(Duration::from_millis(50)).await;
    }

    let reconnect_res = eng_b2.connect_device(&id_a, a2_addr).await;
    assert!(
        reconnect_res.is_err(),
        "revoked peer must not be allowed to reconnect as trusted"
    );

    eng_a2.shutdown().await;
    eng_b2.shutdown().await;
}

#[tokio::test]
async fn tls_rejects_mismatched_pinned_fingerprint_and_unpaired_control_packets() {
    use connect_protocol::{HeartbeatPayload, Packet, PacketType};
    use connect_security::{build_client_config, DeviceIdentity};
    use rustls_pki_types::ServerName;
    use tokio::net::TcpStream;
    use tokio_rustls::TlsConnector;

    let dir_server = TempDir::new().unwrap();
    let tcp_port = free_tcp_port();
    let udp_port = free_udp_port();
    let server = ConnectEngine::start(test_config(
        &dir_server,
        "404OS-Server",
        DeviceType::Desktop,
        tcp_port,
        udp_port,
        udp_port,
    ))
    .await
    .unwrap();

    let rogue_id = DeviceIdentity::generate("rogue".into(), DeviceType::Phone).unwrap();
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), tcp_port);

    // 1. Pinning wrong certificate fingerprint must fail the TLS handshake itself.
    let wrong_fp = "0".repeat(64);
    let bad_cfg = build_client_config(&rogue_id, Some(wrong_fp)).unwrap();
    let tcp = TcpStream::connect(addr).await.unwrap();
    let connector = TlsConnector::from(bad_cfg);
    let sni = ServerName::try_from("404connect.local".to_owned()).unwrap();
    assert!(
        connector.connect(sni.clone(), tcp).await.is_err(),
        "TLS handshake must reject certificate not matching pinned fingerprint"
    );

    // 2. Unpaired TLS peer sending a post-pairing packet (heartbeat) must be rejected.
    let open_cfg = build_client_config(&rogue_id, None).unwrap();
    let tcp2 = TcpStream::connect(addr).await.unwrap();
    let mut tls2 = TlsConnector::from(open_cfg).connect(sni, tcp2).await.unwrap();

    let id_pkt = Packet::new(
        PacketType::DeviceIdentity,
        &connect_protocol::IdentityPayload {
            device_id: rogue_id.device_id().to_owned(),
            device_name: rogue_id.device_name().to_owned(),
            device_type: rogue_id.device_type(),
            protocol_version: connect_protocol::PROTOCOL_VERSION,
            tcp_port: 19999,
            cert_fingerprint: rogue_id.cert_fingerprint().to_owned(),
            capabilities: vec![],
        },
    )
    .unwrap();
    connect_core::transport::write_packet(&mut tls2, &id_pkt)
        .await
        .unwrap();
    let _server_id = connect_core::transport::read_packet(&mut tls2)
        .await
        .unwrap();

    let hb_pkt = Packet::new(PacketType::DeviceHeartbeat, &HeartbeatPayload { sequence: 1 })
        .unwrap();
    connect_core::transport::write_packet(&mut tls2, &hb_pkt)
        .await
        .unwrap();

    // Server must close the connection on unauthorized packet from unpaired device.
    let next_read = time::timeout(
        Duration::from_secs(2),
        connect_core::transport::read_packet(&mut tls2),
    )
    .await
    .expect("timeout waiting for server disconnect");
    assert!(
        next_read.is_err(),
        "server must terminate unpaired session sending protected packets"
    );

    server.shutdown().await;
}
