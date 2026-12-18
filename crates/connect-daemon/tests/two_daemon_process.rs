use std::net::{TcpListener, UdpSocket};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use connect_ipc::{
    DbusConnectionStatus, DbusDeviceInfo, DBUS_MANAGER_INTERFACE, DBUS_OBJECT_PATH,
};
use tempfile::TempDir;
use tokio::time;
use uuid::Uuid;

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_udp() -> u16 {
    UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn free_tcp() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn spawn_daemon(
    data_root: &TempDir,
    name: &str,
    tcp_port: u16,
    udp_port: u16,
    peer_udp_port: u16,
    dbus_name: &str,
) -> ChildGuard {
    let bin = env!("CARGO_BIN_EXE_404-connectd");
    let child = Command::new(bin)
        .arg("--test-mode")
        .arg("--data-root")
        .arg(data_root.path())
        .arg("--device-name")
        .arg(name)
        .arg("--device-type")
        .arg("laptop")
        .arg("--tcp-port")
        .arg(tcp_port.to_string())
        .arg("--udp-port")
        .arg(udp_port.to_string())
        .arg("--peer-udp-target")
        .arg(format!("127.0.0.1:{peer_udp_port}"))
        .arg("--dbus-name")
        .arg(dbus_name)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn 404-connectd");
    ChildGuard(child)
}

async fn wait_for_dbus_proxy<'a>(
    conn: &'a zbus::Connection,
    bus_name: &'a str,
) -> zbus::Proxy<'a> {
    let deadline = time::Instant::now() + Duration::from_secs(6);
    loop {
        if let Ok(proxy) =
            zbus::Proxy::new(conn, bus_name, DBUS_OBJECT_PATH, DBUS_MANAGER_INTERFACE).await
        {
            if proxy
                .call::<_, _, DbusConnectionStatus>("GetConnectionStatus", &())
                .await
                .is_ok()
            {
                return proxy;
            }
        }
        assert!(
            time::Instant::now() < deadline,
            "timed out waiting for D-Bus service {bus_name}"
        );
        time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn two_daemon_processes_pair_and_persist_over_dbus() {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("skipping two-process D-Bus test: DBUS_SESSION_BUS_ADDRESS not set");
        return;
    }

    let dir_a = TempDir::new().unwrap();
    let dir_b = TempDir::new().unwrap();

    let tcp_a = free_tcp();
    let tcp_b = free_tcp();
    let udp_a = free_udp();
    let udp_b = free_udp();

    let suffix = Uuid::new_v4().simple().to_string();
    let bus_a = format!("org._404OS.Connect.ProcA_{suffix}");
    let bus_b = format!("org._404OS.Connect.ProcB_{suffix}");

    let proc_a = spawn_daemon(&dir_a, "404OS-Proc-A", tcp_a, udp_a, udp_b, &bus_a);
    let proc_b = spawn_daemon(&dir_b, "404OS-Proc-B", tcp_b, udp_b, udp_a, &bus_b);

    let conn = zbus::Connection::session().await.unwrap();
    let proxy_a = wait_for_dbus_proxy(&conn, &bus_a).await;
    let proxy_b = wait_for_dbus_proxy(&conn, &bus_b).await;

    let status_a: DbusConnectionStatus = proxy_a.call("GetConnectionStatus", &()).await.unwrap();
    let status_b: DbusConnectionStatus = proxy_b.call("GetConnectionStatus", &()).await.unwrap();

    // Wait for mutual discovery.
    let deadline = time::Instant::now() + Duration::from_secs(6);
    loop {
        let _: () = proxy_a.call("DiscoverDevices", &()).await.unwrap();
        let devs_a: Vec<DbusDeviceInfo> = proxy_a.call("GetDevices", &()).await.unwrap();
        if devs_a.iter().any(|d| d.device_id == status_b.device_id) {
            break;
        }
        assert!(time::Instant::now() < deadline, "A did not discover B");
        time::sleep(Duration::from_millis(150)).await;
    }

    // QR pair via D-Bus.
    let qr_uri: String = proxy_b.call("CreatePairingQr", &()).await.unwrap();
    let sas_code: String = proxy_a.call("PairWithQr", &(qr_uri,)).await.unwrap();

    // Wait briefly for B to receive PairingRequested, then approve.
    let deadline = time::Instant::now() + Duration::from_secs(5);
    loop {
        match proxy_b
            .call::<_, _, String>("PairDevice", &(status_a.device_id.as_str(), sas_code.as_str()))
            .await
        {
            Ok(_) => break,
            Err(_) if time::Instant::now() < deadline => {
                time::sleep(Duration::from_millis(100)).await;
            }
            Err(e) => panic!("PairDevice approval failed on B: {e}"),
        }
    }

    // Confirm both report connected & paired.
    let deadline = time::Instant::now() + Duration::from_secs(6);
    loop {
        let sa: DbusConnectionStatus = proxy_a.call("GetConnectionStatus", &()).await.unwrap();
        let sb: DbusConnectionStatus = proxy_b.call("GetConnectionStatus", &()).await.unwrap();
        if sa.connected_devices == 1 && sb.connected_devices == 1 && sa.paired_devices == 1 {
            break;
        }
        assert!(time::Instant::now() < deadline, "did not reach connected state");
        time::sleep(Duration::from_millis(100)).await;
    }

    // Stop both processes and restart to verify persistence across process restarts.
    drop(proc_a);
    drop(proc_b);
    time::sleep(Duration::from_millis(200)).await;

    let tcp_a2 = free_tcp();
    let tcp_b2 = free_tcp();
    let udp_a2 = free_udp();
    let udp_b2 = free_udp();
    let _proc_a2 = spawn_daemon(&dir_a, "404OS-Proc-A", tcp_a2, udp_a2, udp_b2, &bus_a);
    let _proc_b2 = spawn_daemon(&dir_b, "404OS-Proc-B", tcp_b2, udp_b2, udp_a2, &bus_b);

    let proxy_a2 = wait_for_dbus_proxy(&conn, &bus_a).await;
    let proxy_b2 = wait_for_dbus_proxy(&conn, &bus_b).await;

    let deadline = time::Instant::now() + Duration::from_secs(8);
    loop {
        let sa: DbusConnectionStatus = proxy_a2.call("GetConnectionStatus", &()).await.unwrap();
        let sb: DbusConnectionStatus = proxy_b2.call("GetConnectionStatus", &()).await.unwrap();
        if sa.paired_devices == 1 && sb.paired_devices == 1 && sa.connected_devices == 1 {
            assert_eq!(sa.device_id, status_a.device_id);
            assert_eq!(sb.device_id, status_b.device_id);
            break;
        }
        assert!(
            time::Instant::now() < deadline,
            "restarted daemons did not preserve pairing and reconnect"
        );
        time::sleep(Duration::from_millis(150)).await;
    }
}
