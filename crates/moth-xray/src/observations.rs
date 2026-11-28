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
    #[test]
    fn sample_columns_are_resolved_by_name_and_pid() {
        let zero = parse_sample(b",bytes_out,bytes_in,\nxray.42,0,0,\n", 42).unwrap();
        assert_eq!(
            zero,
            Bytes {
                received: 0,
                sent: 0
            }
        );
        assert!(parse_sample(b",bytes_in,bytes_out,\nxray.43,0,0,\n", 42).is_none());
    }
}
