use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};

use if_addrs::{get_if_addrs, IfAddr};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;

use crate::error::DiscoveryError;

/// Link-local scoped multicast group reserved for 404 Connect LAN discovery.
pub const DISCOVERY_MULTICAST_V4: Ipv4Addr = Ipv4Addr::new(239, 255, 40, 40);

/// Create and bind a non-blocking Tokio `UdpSocket` configured for LAN broadcast & multicast.
pub fn bind_discovery_socket(bind_addr: SocketAddr, join_multicast: bool) -> Result<UdpSocket, DiscoveryError> {
    let domain = match bind_addr {
        SocketAddr::V4(_) => Domain::IPV4,
        SocketAddr::V6(_) => Domain::IPV6,
    };
    let sock = Socket::new(domain, Type::DGRAM, Some(Protocol::UDP))?;
    sock.set_reuse_address(true)?;
    #[cfg(unix)]
    let _ = sock.set_reuse_port(true);
    sock.set_broadcast(true)?;
    sock.set_nonblocking(true)?;
    sock.bind(&bind_addr.into())?;

    if join_multicast {
        if let SocketAddr::V4(_) = bind_addr {
            // Join multicast on all active IPv4 interfaces; ignore failures on restricted sandboxes.
            for iface_ip in active_ipv4_addrs() {
                let _ = sock.join_multicast_v4(&DISCOVERY_MULTICAST_V4, &iface_ip);
            }
            let _ = sock.join_multicast_v4(&DISCOVERY_MULTICAST_V4, &Ipv4Addr::UNSPECIFIED);
            let _ = sock.set_multicast_loop_v4(true);
        }
    }

    let std_sock: std::net::UdpSocket = sock.into();
    Ok(UdpSocket::from_std(std_sock)?)
}

/// Enumerate active non-loopback IPv4 interface addresses.
pub fn active_ipv4_addrs() -> Vec<Ipv4Addr> {
    let Ok(addrs) = get_if_addrs() else {
        return Vec::new();
    };
    addrs
        .into_iter()
        .filter(|iface| !iface.is_loopback())
        .filter_map(|iface| match iface.addr {
            IfAddr::V4(v4) => Some(v4.ip),
            IfAddr::V6(_) => None,
        })
        .collect()
}

/// Enumerate UDP broadcast/multicast destination addresses across current network interfaces.
pub fn discovery_targets(udp_port: u16, extra_targets: &[SocketAddr]) -> Vec<SocketAddr> {
    let mut targets = Vec::new();
    if udp_port > 0 {
        targets.push(SocketAddr::V4(SocketAddrV4::new(
            DISCOVERY_MULTICAST_V4,
            udp_port,
        )));

        if let Ok(ifaces) = get_if_addrs() {
            for iface in ifaces {
                if iface.is_loopback() {
                    continue;
                }
                if let IfAddr::V4(v4) = iface.addr {
                    if let Some(bcast) = v4.broadcast {
                        let candidate = SocketAddr::new(IpAddr::V4(bcast), udp_port);
                        if !targets.contains(&candidate) {
                            targets.push(candidate);
                        }
                    }
                }
            }
        }
    }

    for extra in extra_targets {
        if !targets.contains(extra) {
            targets.push(*extra);
        }
    }
    targets
}
