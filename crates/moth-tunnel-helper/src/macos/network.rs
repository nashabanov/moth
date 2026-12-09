//! All installed routes point directly to the leased utun. Kernel interface
//! detach retires them even if the helper exits before explicit release.
use std::{
    ffi::{CStr, CString, c_void},
    io::{self, Read},
    net::IpAddr,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::net::UnixStream,
    },
    process::{Command, Stdio},
    ptr::NonNull,
    time::{Duration, Instant},
};

const IPV4_LOCAL: &CStr = c"198.18.0.1";
const IPV4_PEER: &CStr = c"198.18.0.2";
const IPV6_LOCAL: &CStr = c"fd6d:6f74:6800::1";

unsafe extern "C" {
    fn moth_install_resolver(
        generation: *const u8,
        address: *const libc::c_char,
        interface: *const libc::c_char,
        ipv4_local: *const libc::c_char,
        ipv4_peer: *const libc::c_char,
        ipv6_local: *const libc::c_char,
    ) -> *mut c_void;
    fn moth_release_resolver(store: *mut c_void);
}

pub(super) struct Resolver(NonNull<c_void>);

impl Drop for Resolver {
    fn drop(&mut self) {
        // SAFETY: this wrapper owns the one retained session returned by the adapter.
        unsafe { moth_release_resolver(self.0.as_ptr()) };
    }
}

pub(super) struct ActiveNetwork {
    _resolver: Resolver,
    notifications: OwnedFd,
    interface: String,
}

fn route_notifications() -> io::Result<OwnedFd> {
    // SAFETY: socket takes scalar constants and returns a fresh FD. This
    // helper holds exclusive admission until all CLOEXEC flags are installed.
    let fd = unsafe { libc::socket(libc::PF_ROUTE, libc::SOCK_RAW, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: success transferred the newly opened descriptor to this scope.
    let socket = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: fd is still owned and F_SETFD consumes a scalar flag.
    if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(socket)
}

impl ActiveNetwork {
    pub(super) fn await_control(&self, channel: &UnixStream) -> io::Result<()> {
        let mut fds = [
            libc::pollfd {
                fd: channel.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: self.notifications.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        loop {
            // SAFETY: both owned descriptors outlive the poll, and the array
            // has exactly the number of writable elements passed to libc.
            if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, -1) } < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            if fds[0].revents != 0 {
                return Ok(());
            }
            let mut prefix = [0u8; 4];
            // SAFETY: recv writes at most four bytes. PF_ROUTE is a message
            // socket; the remainder is discarded. Only the common header
            // version and type are needed to trigger a fresh kernel inventory.
            if unsafe { libc::recv(fds[1].fd, prefix.as_mut_ptr().cast(), prefix.len(), 0) } != 4 {
                return Err(super::invalid());
            }
            if i32::from(prefix[2]) != libc::RTM_VERSION {
                return Err(super::invalid());
            }
            if matches!(
                i32::from(prefix[3]),
                libc::RTM_ADD
                    | libc::RTM_CHANGE
                    | libc::RTM_DELETE
                    | libc::RTM_NEWADDR
                    | libc::RTM_DELADDR
                    | libc::RTM_IFINFO
            ) {
                verify_coverage(&self.interface, Instant::now() + Duration::from_secs(2))?;
            }
        }
    }
}

fn verify_coverage(interface: &str, deadline: Instant) -> io::Result<()> {
    let inventory = command("/usr/sbin/netstat", &["-rn"], true, deadline)?;
    if coverage_complete(&inventory, interface)? {
        Ok(())
    } else {
        Err(super::invalid())
    }
}

fn command(program: &str, args: &[&str], capture: bool, deadline: Instant) -> io::Result<String> {
    let mut child = Command::new(program)
        .env_clear()
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(if capture {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()?;
    let output = child.stdout.take().map(|stdout| {
        std::thread::spawn(move || {
            let mut text = String::new();
            const LIMIT: u64 = 4 * 1024 * 1024;
            stdout.take(LIMIT + 1).read_to_string(&mut text)?;
            if text.len() as u64 > LIMIT {
                return Err(super::invalid());
            }
            Ok(text)
        })
    });
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err(super::invalid()),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                child.wait()?;
                return Err(io::ErrorKind::TimedOut.into());
            }
        }
    }
    match output {
        Some(reader) => reader.join().map_err(|_| super::invalid())?,
        None => Ok(String::new()),
    }
}

// Darwin netstat abbreviates IPv4 networks at octet boundaries.
fn destination(text: &str) -> io::Result<ipnet::IpNet> {
    let (address, prefix) = text
        .split_once('/')
        .map_or((text, None), |(a, p)| (a, Some(p)));
    let (ip, default_prefix) = if address.contains(':') {
        (
            address.parse::<IpAddr>().map_err(|_| super::invalid())?,
            128,
        )
    } else {
        let mut octets = [0; 4];
        let mut length = 0;
        for (i, value) in address.split('.').enumerate() {
            *octets.get_mut(i).ok_or_else(super::invalid)? =
                value.parse().map_err(|_| super::invalid())?;
            length += 8;
        }
        (IpAddr::from(octets), length)
    };
    let length = prefix
        .map(str::parse)
        .transpose()
        .map_err(|_| super::invalid())?
        .unwrap_or(default_prefix);
    ipnet::IpNet::new(ip, length)
        .map(|net| net.trunc())
        .map_err(|_| super::invalid())
}

type RoutingTable<'a> = std::collections::BTreeMap<ipnet::IpNet, (&'a str, bool)>;

fn routing_table(inventory: &str) -> io::Result<RoutingTable<'_>> {
    use std::collections::BTreeMap;
    let mut routes = BTreeMap::new();
    for line in inventory.lines() {
        let mut fields = line.split_ascii_whitespace();
        let (Some(dst), Some(_), Some(flags), Some(interface)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if !flags.contains('U')
            || flags.contains('I')
            || flags.contains('b')
            || flags.contains('m')
            || dst == "default"
            || dst.contains('%')
        {
            continue;
        }
        let network = destination(dst)?;
        let host = flags.contains('H');
        let entry = routes.entry(network).or_insert((interface, host));
        if host {
            *entry = (interface, true);
        }
    }
    Ok(routes)
}

const DEFAULT_HALVES: [(&str, &str); 4] = [
    ("-inet", "0.0.0.0/1"),
    ("-inet", "128.0.0.0/1"),
    ("-inet6", "::/1"),
    ("-inet6", "8000::/1"),
];

fn coverage_complete(inventory: &str, tunnel: &str) -> io::Result<bool> {
    let routes = routing_table(inventory)?;
    for (_, prefix) in DEFAULT_HALVES {
        if routes.get(&destination(prefix)?).map(|r| r.0) != Some(tunnel) {
            return Ok(false);
        }
    }
    Ok(uncovered(&routes, tunnel)?.is_empty())
}

fn uncovered(
    routes: &RoutingTable<'_>,
    tunnel: &str,
) -> io::Result<std::collections::BTreeSet<ipnet::IpNet>> {
    let mut needed = std::collections::BTreeSet::new();
    for (&network, &(interface, host)) in routes {
        if interface == tunnel || interface == "lo0" || network.prefix_len() == 0 {
            continue;
        }
        let address = network.network();
        if address.is_loopback()
            || address.is_multicast()
            || match address {
                IpAddr::V4(v4) => v4.is_broadcast() || v4.is_link_local(),
                IpAddr::V6(v6) => v6.is_unicast_link_local(),
            }
        {
            continue;
        }
        // Never replace another owner's host route. As long as an exact
        // physical route survives there is no more-specific tunnel route.
        if network.prefix_len() == network.max_prefix_len() {
            if host {
                return Err(super::invalid());
            }
            needed.insert(network);
            continue;
        }
        for half in network
            .subnets(network.prefix_len() + 1)
            .map_err(|_| super::invalid())?
        {
            if !routes.contains_key(&half) {
                needed.insert(half);
            }
        }
    }
    Ok(needed)
}

pub(super) fn commit(
    interface: &std::os::fd::OwnedFd,
    generation: &[u8; 16],
    resolver: IpAddr,
    server: IpAddr,
) -> io::Result<ActiveNetwork> {
    let index = super::index(interface.as_raw_fd())?;
    let mut bytes = [0; libc::IFNAMSIZ as usize];
    // SAFETY: the live utun FD pins its index and the output has IFNAMSIZ bytes.
    if unsafe { libc::if_indextoname(index as u32, bytes.as_mut_ptr()) }.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: if_indextoname succeeded and terminated the string inside bytes.
    let name = unsafe { CStr::from_ptr(bytes.as_ptr()) }
        .to_str()
        .map_err(|_| super::invalid())?;
    let deadline = Instant::now() + Duration::from_secs(3);
    command(
        "/sbin/ifconfig",
        &[
            name,
            "inet",
            IPV4_LOCAL.to_str().expect("ASCII tunnel address"),
            IPV4_PEER.to_str().expect("ASCII tunnel address"),
            "netmask",
            "255.255.255.255",
            "mtu",
            "1500",
            "up",
        ],
        false,
        deadline,
    )?;
    command(
        "/sbin/ifconfig",
        &[
            name,
            "inet6",
            IPV6_LOCAL.to_str().expect("ASCII tunnel address"),
            "prefixlen",
            "128",
            "alias",
        ],
        false,
        deadline,
    )?;
    for (family, network) in DEFAULT_HALVES {
        command(
            "/sbin/route",
            &["-n", "add", family, "-net", network, "-interface", name],
            false,
            deadline,
        )?;
    }
    // A connected subnet can outrank the split defaults. The selected peer
    // needs an ordinary application path through the tunnel too. The engine
    // alone uses a socket scoped to the physical interface.
    let uses_tunnel = |ip: IpAddr| -> io::Result<bool> {
        let output = command(
            "/sbin/route",
            &[
                "-n",
                "get",
                if ip.is_ipv4() { "-inet" } else { "-inet6" },
                &ip.to_string(),
            ],
            true,
            deadline,
        )?;
        Ok(output.lines().any(|line| {
            line.trim()
                .strip_prefix("interface:")
                .is_some_and(|value| value.trim() == name)
        }))
    };
    for ip in [server, resolver] {
        if !uses_tunnel(ip)? {
            if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
                return Err(super::invalid());
            }
            command(
                "/sbin/route",
                &[
                    "-n",
                    "add",
                    if ip.is_ipv4() { "-inet" } else { "-inet6" },
                    "-host",
                    &ip.to_string(),
                    "-interface",
                    name,
                ],
                false,
                deadline,
            )?;
            if !uses_tunnel(ip)? {
                return Err(super::invalid());
            }
        }
    }
    let inventory = || command("/usr/sbin/netstat", &["-rn"], true, deadline);
    for network in uncovered(&routing_table(&inventory()?)?, name)? {
        let host = network.prefix_len() == network.max_prefix_len();
        let target = if host {
            network.addr().to_string()
        } else {
            network.to_string()
        };
        command(
            "/sbin/route",
            &[
                "-n",
                "add",
                if network.addr().is_ipv4() {
                    "-inet"
                } else {
                    "-inet6"
                },
                if host { "-host" } else { "-net" },
                &target,
                "-interface",
                name,
            ],
            false,
            deadline,
        )?;
    }
    let notifications = route_notifications()?;
    verify_coverage(name, deadline)?;
    let address = resolver.to_string();
    let address = CString::new(address).map_err(|_| super::invalid())?;
    // SAFETY: all pointers are live for the call. Success transfers one
    // retained SCDynamicStoreRef whose temporary key is owned by this session.
    let resolver = NonNull::new(unsafe {
        moth_install_resolver(
            generation.as_ptr(),
            address.as_ptr(),
            bytes.as_ptr(),
            IPV4_LOCAL.as_ptr(),
            IPV4_PEER.as_ptr(),
            IPV6_LOCAL.as_ptr(),
        )
    })
    .map(Resolver)
    .ok_or_else(super::invalid)?;
    Ok(ActiveNetwork {
        _resolver: resolver,
        notifications,
        interface: name.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn missing(inventory: &str) -> io::Result<std::collections::BTreeSet<ipnet::IpNet>> {
        uncovered(&routing_table(inventory)?, "utun4")
    }

    #[test]
    fn release_when_a_split_default_disappears_even_without_a_physical_replacement() {
        let routes = "0/1 link#8 US utun4\n128.0/1 link#8 US utun4\n::/1 link#8 US utun4\n8000::/1 link#8 US utun4\n";
        assert!(coverage_complete(routes, "utun4").unwrap());
        let (_, remaining) = routes.split_once('\n').unwrap();
        assert!(!coverage_complete(remaining, "utun4").unwrap());
    }

    #[test]
    fn host_route_can_cover_a_darwin_host_length_network() {
        let routes = "192.0.2.1/32 link#7 UCS en0\n";
        let target = "192.0.2.1/32".parse().unwrap();
        assert!(missing(routes).unwrap().contains(&target));
        for interface in ["lo0", "utun4"] {
            let covered = format!("192.0.2.1 link#8 UHS {interface}\n{routes}");
            assert!(missing(&covered).unwrap().is_empty());
        }
    }

    #[test]
    fn more_specific_physical_routes_require_full_coverage_before_readiness() {
        let routes = "Internet:\nDestination Gateway Flags Netif Expire\ndefault 192.0.2.1 UGSc en0\n198.51.100.44/31 192.0.2.1 UGS en0\n198.51.100.45 link#7 UHS utun4\n";
        let needed = missing(routes).unwrap();
        assert_eq!(
            needed.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["198.51.100.44/32"]
        );
        let covered = format!("{routes}198.51.100.44 link#7 UHS utun4\n");
        assert!(missing(&covered).unwrap().is_empty());
        assert!(missing(&format!("{routes}198.51.100.44 192.0.2.2 UGHS en1\n")).is_err());
    }
}
