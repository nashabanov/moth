use super::*;
use tokio::net::UnixStream;

/// Ask the profile resolver for the root NS set over the packet engine's
/// private DNS-only inbound. A matching answer verifies the selected outbound
/// before the helper diverts application traffic or changes the system resolver.
pub(super) async fn outer_dns(path: &Path) -> Result<(), Fault> {
    let fault = Fault::TunnelOuterPath;
    let mut socket = loop {
        match UnixStream::connect(path).await {
            Ok(socket) => break socket,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) =>
            {
                sleep(Duration::from_millis(20)).await
            }
            Err(_) => return Err(fault),
        }
    };
    let mut query = [0, 17, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1];
    // SAFETY: arc4random takes no arguments and returns a random scalar.
    let id = (unsafe { libc::arc4random() } as u16).to_be_bytes();
    query[2..4].copy_from_slice(&id);
    socket.write_all(&query).await.map_err(|_| fault)?;
    let length = usize::from(socket.read_u16().await.map_err(|_| fault)?);
    let mut reply = vec![0; length];
    socket.read_exact(&mut reply).await.map_err(|_| fault)?;
    if reply.len() < 30
        || reply[..2] != id
        || reply[2] & 0xfa != 0x80
        || reply[3] & 0x0f != 0
        || reply[4..6] != [0, 1]
        || reply[6..8] == [0, 0]
        || reply[12..17] != query[14..]
    {
        return Err(fault);
    }
    Ok(())
}

fn underlay_active(inventory: &str) -> bool {
    let mut lines = inventory.lines();
    let Some(flags) = lines
        .next()
        .and_then(|line| line.split_once('<'))
        .and_then(|(_, rest)| rest.split_once('>'))
        .map(|(flags, _)| flags)
    else {
        return false;
    };
    flags.split(',').any(|flag| flag == "UP")
        && lines
            .filter_map(|line| line.trim().strip_prefix("status:"))
            .all(|status| status.trim() == "active")
}

fn split_defaults(inventory: &str, interface: &str) -> bool {
    let mut halves = [false; 4];
    for line in inventory.lines() {
        let mut fields = line.split_ascii_whitespace();
        let slot = match fields.next() {
            Some("0/1" | "0.0/1" | "0.0.0/1" | "0.0.0.0/1") => 0,
            Some("128/1" | "128.0/1" | "128.0.0/1" | "128.0.0.0/1") => 1,
            Some("::/1") => 2,
            Some("8000::/1") => 3,
            _ => continue,
        };
        let flags = fields.nth(1).unwrap_or_default();
        if flags.contains('U') && !flags.contains('I') && fields.next() == Some(interface) {
            halves[slot] = true;
        }
    }
    halves == [true; 4]
}

fn default_resolver(inventory: &str, expected: std::net::IpAddr) -> bool {
    let Some((_, first)) = inventory.split_once("resolver #1\n") else {
        return false;
    };
    let section = first.lines().take_while(|line| {
        !line.starts_with("resolver #") && !line.starts_with("DNS configuration")
    });
    let dual_stack = section.clone().any(|line| {
        let Some((key, flags)) = line.split_once(':') else {
            return false;
        };
        key.trim() == "flags"
            && ["Request A records", "Request AAAA records"]
                .iter()
                .all(|family| flags.split(',').any(|flag| flag.trim() == *family))
    });
    let mut servers = section.filter_map(|line| {
        let (key, value) = line.trim().split_once(':')?;
        key.starts_with("nameserver[")
            .then(|| value.trim().parse::<std::net::IpAddr>().ok())
    });
    dual_stack && servers.next() == Some(Some(expected)) && servers.next().is_none()
}

pub(super) fn tunnel_name(fd: &std::os::fd::OwnedFd) -> Result<String, Fault> {
    use std::os::fd::AsRawFd;
    let mut name = [0u8; libc::IFNAMSIZ as usize];
    let mut len = name.len() as libc::socklen_t;
    // SAFETY: the live connected FD and the length-bound output buffer are
    // valid for this query. The returned bytes are checked before use.
    let result = unsafe {
        libc::getsockopt(
            fd.as_raw_fd(),
            libc::SYSPROTO_CONTROL,
            libc::UTUN_OPT_IFNAME,
            name.as_mut_ptr().cast(),
            &mut len,
        )
    };
    let fault = Fault::TunnelForwardingUnverified;
    if result != 0 {
        return Err(fault);
    }
    let bytes = name.get(..len as usize).ok_or(fault)?;
    let name = std::ffi::CStr::from_bytes_until_nul(bytes)
        .ok()
        .and_then(|n| n.to_str().ok())
        .ok_or(fault)?;
    if !name.starts_with("utun") {
        return Err(fault);
    }
    Ok(name.to_owned())
}

pub(super) async fn route(
    session: &mut Session,
    addr: std::net::IpAddr,
    scope: Option<&str>,
) -> Result<(String, Option<String>), Fault> {
    let fault = Fault::TunnelForwardingUnverified;
    let mut cmd = session.command(Path::new("/sbin/route"));
    cmd.args(["-n", "get", if addr.is_ipv4() { "-inet" } else { "-inet6" }]);
    if let Some(scope) = scope {
        cmd.args(["-ifscope", scope]);
    }
    cmd.arg(addr.to_string());
    let bytes = session.helper(cmd, true, fault).await?;
    let output = std::str::from_utf8(&bytes).map_err(|_| fault)?;
    let field = |key: &str| {
        output
            .lines()
            .find_map(|line| line.trim().strip_prefix(key))
            .map(str::trim)
    };
    let name = field("interface:")
        .filter(|name| {
            !name.is_empty()
                && name.len() < libc::IFNAMSIZ as usize
                && name.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
        .ok_or(fault)?;
    Ok((name.into(), field("gateway:").map(str::to_owned)))
}

fn system_addresses(output: &str) -> impl Iterator<Item = std::net::IpAddr> + '_ {
    output.lines().filter_map(|line| {
        let (key, value) = line.split_once(':')?;
        match key {
            "ip_address" => value
                .trim()
                .parse::<std::net::Ipv4Addr>()
                .ok()
                .map(Into::into),
            "ipv6_address" => value
                .trim()
                .parse::<std::net::Ipv6Addr>()
                .ok()
                .map(Into::into),
            _ => None,
        }
    })
}

pub(super) async fn lookup(
    session: &mut Session,
    host: &str,
    fault: Fault,
) -> Result<Vec<std::net::IpAddr>, Fault> {
    if let Ok(ip) = host.parse() {
        return Ok(vec![ip]);
    }
    // A getaddrinfo call on a runtime blocking thread can survive cancellation.
    // The session owns this child and reaps it on timeout or shutdown.
    let mut command = session.command(Path::new("/usr/bin/dscacheutil"));
    command.args(["-q", "host", "-a", "name", host]);
    let result = session.helper(command, true, fault).await?;
    Ok(system_addresses(std::str::from_utf8(&result).map_err(|_| fault)?).collect())
}

fn verification_addresses(
    addresses: &[std::net::IpAddr],
) -> Result<[std::net::SocketAddr; 2], Fault> {
    let v4 = addresses.iter().find(|a| a.is_ipv4());
    let v6 = addresses.iter().find(|a| a.is_ipv6());
    let fault = Fault::TunnelForwardingUnverified;
    Ok([
        (*v4.ok_or(fault)?, 443).into(),
        (*v6.ok_or(fault)?, 443).into(),
    ])
}

pub(super) struct Paths {
    pub tunnel: String,
    pub underlay: (String, Option<String>),
    pub server: std::net::IpAddr,
    pub resolver: std::net::IpAddr,
}

impl Paths {
    pub async fn check(&self, session: &mut Session) -> Result<(), Fault> {
        let fault = Fault::TunnelForwardingUnverified;
        let mut interface = session.command(Path::new("/sbin/ifconfig"));
        interface.arg(&self.underlay.0);
        let state = session.helper(interface, true, fault).await?;
        if !underlay_active(std::str::from_utf8(&state).map_err(|_| fault)?)
            || route(session, self.server, Some(&self.underlay.0)).await? != self.underlay
        {
            return Err(fault);
        }
        let mut inventory = session.command(Path::new("/usr/sbin/netstat"));
        inventory.arg("-rn");
        let routes = session.helper(inventory, true, fault).await?;
        if !split_defaults(
            std::str::from_utf8(&routes).map_err(|_| fault)?,
            &self.tunnel,
        ) {
            return Err(fault);
        }
        for address in [self.resolver, self.server] {
            if route(session, address, None).await?.0 != self.tunnel {
                return Err(fault);
            }
        }
        let mut cmd = session.command(Path::new("/usr/sbin/scutil"));
        cmd.arg("--dns");
        let bytes = session.helper(cmd, true, fault).await?;
        if !default_resolver(
            std::str::from_utf8(&bytes).map_err(|_| fault)?,
            self.resolver,
        ) {
            return Err(fault);
        }
        Ok(())
    }

    pub async fn forwarding(&self, session: &mut Session) -> Result<(), Fault> {
        let fault = Fault::TunnelForwardingUnverified;
        let origin = url::Url::parse(moth_core::observations::VERIFY_URL).map_err(|_| fault)?;
        let host = origin.host_str().ok_or(fault)?;
        let addresses = lookup(session, host, fault).await?;
        let [v4, v6] = verification_addresses(&addresses)?;
        for address in [v4, v6] {
            if route(session, address.ip(), None).await?.0 != self.tunnel {
                return Err(fault);
            }
        }
        let receipt = async |address| {
            let client = reqwest::Client::builder()
                .no_proxy()
                .resolve(host, address)
                .redirect(reqwest::redirect::Policy::none())
                .timeout(PREFLIGHT)
                .build()
                .map_err(|_| fault)?;
            let response = client.get(origin.clone()).send().await.map_err(|_| fault)?;
            if response.status().as_u16() != 204 {
                return Err(fault);
            }
            Ok(())
        };
        tokio::try_join!(receipt(v4), receipt(v6))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn outer_server_can_have_only_one_address_family() {
        let answers = "name: example.test\nip_address: 192.0.2.4\nip_address: 192.0.2.5";
        assert_eq!(super::system_addresses(answers).count(), 2);
    }

    #[test]
    fn verify_destinations_require_a_system_answer_for_each_family() {
        let answers = "name: example.test\nipv6_address: 2001:db8::44\n\nname: example.test\nip_address: 192.0.2.44\n";
        let [v4, v6] =
            super::verification_addresses(&super::system_addresses(answers).collect::<Vec<_>>())
                .unwrap();
        assert_eq!(v4.to_string(), "192.0.2.44:443");
        assert_eq!(v6.to_string(), "[2001:db8::44]:443");
        assert!(super::verification_addresses(&["192.0.2.44".parse().unwrap()]).is_err());
    }

    #[test]
    fn underlay_must_be_up_and_have_carrier_when_reported() {
        let active = "feth0: flags=8843<UP,BROADCAST,RUNNING,SIMPLEX,MULTICAST> mtu 1500\n  status: active\n";
        assert!(super::underlay_active(active));
        assert!(!super::underlay_active(
            &active.replace("status: active", "status: inactive")
        ));
        assert!(!super::underlay_active(&active.replace("<UP,", "<")));
        assert!(super::underlay_active(
            "utun0: flags=8051<UP,POINTOPOINT,RUNNING,MULTICAST> mtu 1500"
        ));
    }

    #[test]
    fn default_routes_must_cover_both_halves_of_both_families_on_the_lease() {
        let routes = "0/1 link#8 UCS utun2\n128.0/1 link#8 UCS utun2\n::/1 link#8 US utun2\n8000::/1 link#8 US utun2\n";
        assert!(super::split_defaults(routes, "utun2"));
        assert!(!super::split_defaults(
            &routes.replace("US utun2", "US en0"),
            "utun2"
        ));
        assert!(!super::split_defaults(
            &routes.replace("UCS utun2", "UCSI utun2"),
            "utun2"
        ));
    }

    #[test]
    fn supplemental_or_scoped_resolver_does_not_prove_system_default() {
        let dns = "2001:db8::53".parse().unwrap();
        let other = "resolver #1\n  nameserver[0] : 192.0.2.1\nresolver #2\n  nameserver[0] : 2001:db8::53\n";
        assert!(!super::default_resolver(other, dns));
        let active = "DNS configuration\n\nresolver #1\n  nameserver[0] : 2001:db8::53\n  flags    : Supplemental, Request A records, Request AAAA records\n\nDNS configuration (for scoped queries)\n\nresolver #1\n  nameserver[0] : 192.0.2.1\n";
        assert!(super::default_resolver(active, dns));
        assert!(!super::default_resolver(
            &active.replace(", Request AAAA records", ""),
            dns
        ));
    }
}
