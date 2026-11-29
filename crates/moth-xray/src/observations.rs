use crate::config::ProxyEndpoint;
use moth_core::observations::{Bytes, Check, CheckOutcome, Protocol};
use std::time::{Duration, Instant, SystemTime};
use url::Url;
pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub(crate) fn http_client(endpoint: ProxyEndpoint) -> Option<reqwest::Client> {
    let scheme = match endpoint.protocol {
        Protocol::Http => "http",
        Protocol::Socks5 => "socks5h",
    };
    let proxy = reqwest::Proxy::all(format!("{scheme}://{}", endpoint.address)).ok()?;
    reqwest::Client::builder()
        .no_proxy()
        .proxy(proxy)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(10))
        .pool_max_idle_per_host(0)
        .build()
        .ok()
}
pub(crate) async fn check(client: Option<reqwest::Client>, origin: Url) -> Check {
    let start = Instant::now();
    let outcome = match client {
        None => CheckOutcome::Setup,
        Some(c) => match tokio::time::timeout(Duration::from_secs(10), c.head(origin).send()).await
        {
            Ok(Ok(r)) if r.status().is_success() => CheckOutcome::Reachable,
            Ok(Ok(_)) => CheckOutcome::Response,
            Ok(Err(e)) if e.is_timeout() => CheckOutcome::Timeout,
            Err(_) => CheckOutcome::Timeout,
            Ok(Err(_)) => CheckOutcome::Connection,
        },
    };
    Check {
        outcome,
        observed_at_unix_ms: now(),
        elapsed_ms: (outcome == CheckOutcome::Reachable)
            .then(|| start.elapsed().as_millis() as u64),
    }
}

pub(crate) fn parse_sample(output: &[u8], pid: u32) -> Option<Bytes> {
    let mut lines = std::str::from_utf8(output).ok()?.lines();
    let header: Vec<_> = lines.next()?.split(',').collect();
    let rx = header.iter().position(|v| *v == "bytes_in")?;
    let tx = header.iter().position(|v| *v == "bytes_out")?;
    let fields: Vec<_> = lines.next()?.split(',').collect();
    if lines.next().is_some() || fields.first()?.rsplit_once('.')?.1.parse::<u32>().ok()? != pid {
        return None;
    }
    Some(Bytes {
        received: fields.get(rx)?.parse().ok()?,
        sent: fields.get(tx)?.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use moth_core::observations::{Outbound, OutboundProtocol, Security, Transport};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        time::timeout,
    };

    #[tokio::test]
    async fn https_checks_use_connect_or_remote_dns_through_the_selected_proxy() {
        const HOST: &str = "moth-origin.invalid";
        for protocol in [Protocol::Http, Protocol::Socks5] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let endpoint = ProxyEndpoint {
                protocol,
                address: listener.local_addr().unwrap(),
                outbound: Outbound {
                    protocol: OutboundProtocol::Vless,
                    transport: Transport::Raw,
                    security: Security::Tls,
                },
            };
            let handshake = async {
                let (mut socket, _) = listener.accept().await.unwrap();
                match protocol {
                    Protocol::Http => {
                        let mut request = Vec::new();
                        while !request.ends_with(b"\r\n\r\n") && request.len() < 1024 {
                            request.push(socket.read_u8().await.unwrap());
                        }
                        assert!(
                            request.starts_with(b"CONNECT moth-origin.invalid:443 HTTP/1.1\r\n")
                        );
                        assert!(request.ends_with(b"\r\n\r\n"));
                        socket
                            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                            .await
                            .unwrap();
                    }
                    Protocol::Socks5 => {
                        let mut greeting = [0; 3];
                        socket.read_exact(&mut greeting).await.unwrap();
                        assert_eq!(greeting, [5, 1, 0]);
                        socket.write_all(&[5, 0]).await.unwrap();
                        let mut request = [0; 5];
                        socket.read_exact(&mut request).await.unwrap();
                        assert_eq!(request, [5, 1, 0, 3, HOST.len() as u8]);
                        let mut host = vec![0; HOST.len()];
                        socket.read_exact(&mut host).await.unwrap();
                        assert_eq!(host, HOST.as_bytes());
                        assert_eq!(socket.read_u16().await.unwrap(), 443);
                        socket
                            .write_all(&[5, 2, 0, 1, 0, 0, 0, 0, 0, 0])
                            .await
                            .unwrap();
                    }
                }
            };
            let client = http_client(endpoint).unwrap();
            let origin = Url::parse(&format!("https://{HOST}/")).unwrap();
            let (result, ()) = timeout(Duration::from_secs(3), async {
                tokio::join!(check(Some(client), origin), handshake)
            })
            .await
            .unwrap();
            assert_eq!(result.outcome, CheckOutcome::Connection);
            assert_eq!(result.elapsed_ms, None);
        }
    }

    #[test]
    fn sample_columns_are_resolved_by_name_and_pid() {
        assert_eq!(
            parse_sample(b",bytes_out,bytes_in,\nxray.42,17,31,\n", 42),
            Some(Bytes {
                received: 31,
                sent: 17
            })
        );
        assert_eq!(
            parse_sample(b",bytes_in,bytes_out,\nxray.42,0,0,\n", 42),
            Some(Bytes {
                received: 0,
                sent: 0
            })
        );
        for output in [
            ",bytes_in,bytes_out,\nxray.43,0,0,\n",
            ",bytes_in,bytes_out,\n",
            ",bytes_in,bytes_out,\nxray.42,17",
            ",bytes_in,bytes_out,\nxray.42,-1,10,\n",
            ",bytes_in,bytes_out,\nxray.42,0,0,\ntail",
            ",bytes_in,unknown,\nxray.42,0,0,\n",
        ] {
            assert_eq!(parse_sample(output.as_bytes(), 42), None, "{output:?}");
        }
    }
}
