use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};

use connect_core::{ConnectEngine, CoreConfig};
use connect_ipc::{
    start_dbus_service, DbusConnectionStatus, DbusDeviceInfo, DbusPluginStatus, DBUS_MANAGER_INTERFACE,
    DBUS_OBJECT_PATH,
};
use connect_protocol::DeviceType;
use connect_security::XdgPaths;
use tempfile::TempDir;
use tokio::sync::watch;
use uuid::Uuid;

#[tokio::test]
async fn dbus_interface_exposes_methods_and_plugins() {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("skipping D-Bus integration test: DBUS_SESSION_BUS_ADDRESS not set");
        return;
    }

    let udp_sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    let udp_port = udp_sock.local_addr().unwrap().port();
    drop(udp_sock);

    let tcp_sock = TcpListener::bind("127.0.0.1:0").unwrap();
    let tcp_port = tcp_sock.local_addr().unwrap().port();
    drop(tcp_sock);

    let dir = TempDir::new().unwrap();
    let cfg = CoreConfig {
        device_name: Some("dbus-test-node".into()),
        device_type: DeviceType::Desktop,
        tcp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), tcp_port),
        udp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), udp_port),
        enable_mdns: false,
        enable_multicast: false,
        paths: Some(XdgPaths::from_root(dir.path())),
        ..CoreConfig::default()
    };

    let engine = ConnectEngine::start(cfg).await.unwrap();
    let (sd_tx, sd_rx) = watch::channel(false);
    let bus_name = format!(
        "org._404OS.Connect.Test_{}",
        Uuid::new_v4().simple()
    );

    let _service_conn = start_dbus_service(engine.clone(), &bus_name, sd_rx)
        .await
        .expect("D-Bus service starts");

    let client = zbus::Connection::session().await.unwrap();
    let proxy = zbus::Proxy::new(&client, bus_name.as_str(), DBUS_OBJECT_PATH, DBUS_MANAGER_INTERFACE)
        .await
        .unwrap();

    let status: DbusConnectionStatus = proxy
        .call("GetConnectionStatus", &())
        .await
        .expect("GetConnectionStatus succeeds");
    assert_eq!(status.device_name, "dbus-test-node");
    assert_eq!(status.tcp_port, tcp_port);
    assert_eq!(status.udp_port, udp_port);

    let devices: Vec<DbusDeviceInfo> = proxy
        .call("GetDevices", &())
        .await
        .expect("GetDevices succeeds");
    assert!(devices.is_empty());

    let _: () = proxy
        .call("DiscoverDevices", &())
        .await
        .expect("DiscoverDevices succeeds");

    let _: () = proxy
        .call("DisablePlugin", &("clipboard",))
        .await
        .expect("DisablePlugin succeeds");
    let plugins: Vec<DbusPluginStatus> = proxy
        .call("ListPlugins", &())
        .await
        .expect("ListPlugins succeeds");
    let clipboard = plugins.iter().find(|p| p.name == "clipboard").unwrap();
    assert!(!clipboard.enabled);

    let _: () = proxy
        .call("EnablePlugin", &("clipboard",))
        .await
        .expect("EnablePlugin succeeds");

    let qr: String = proxy
        .call("CreatePairingQr", &())
        .await
        .expect("CreatePairingQr succeeds");
    assert!(qr.starts_with("404connect://pair?data="));

    let _ = sd_tx.send(true);
    engine.shutdown().await;
}
