use moth_core::lifecycle::{Input, Phase};
use moth_core::observations::{CheckOutcome, origin};
use moth_transport::{
    client,
    ipc::{Error, Request},
};
use moth_tui::ping::{Measurement, Method};
use std::{
    io,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    process::Stdio,
    time::{Duration, SystemTime},
};
use tokio::{io::AsyncReadExt, net::TcpStream, process::Command, sync::oneshot, time::Instant};

const BUDGET: Duration = Duration::from_secs(10);
const OUTPUT_LIMIT: u64 = 16 * 1024;

pub(crate) async fn measure(
    input: Input,
    method: Method,
    cancel: oneshot::Receiver<()>,
) -> Result<Measurement, String> {
    if let Method::Proxy(target) = method {
        return tokio::select! {
            biased;
            _ = cancel => Err("Cancelled.".into()),
            result = proxy(input, target) => result,
        };
    }
    let (host, port) =
        moth_xray::config::direct_target(&input.bytes).map_err(|_| "Invalid saved endpoint.")?;
    direct(host, port, method, cancel, BUDGET, SystemTime::now).await
}

async fn direct(
    host: String,
    port: u16,
    method: Method,
    mut cancel: oneshot::Receiver<()>,
    budget: Duration,
    timestamp: impl FnOnce() -> SystemTime,
) -> Result<Measurement, String> {
    let deadline = Instant::now() + budget;
    let addresses = resolve(host, port, deadline, &mut cancel).await?;
    let elapsed_ms = match method {
        Method::Tcp => {
            let start = Instant::now();
            tokio::select! {
                biased;
                _ = &mut cancel => return Err("Cancelled.".into()),
                _ = tokio::time::sleep_until(deadline) => return Err("Timed out.".into()),
                result = TcpStream::connect(addresses.as_slice()) => {
                    result.map_err(|_| "Could not connect to the saved server.")?;
                }
            }
            start.elapsed().as_millis() as u64
        }
        Method::Icmp => icmp(addresses[0].ip(), deadline, &mut cancel).await?,
        Method::Proxy(_) => unreachable!(),
    };
    let observed_at_unix_ms = timestamp()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|_| "The system clock precedes the Unix epoch.")?
        .as_millis() as u64;
    Ok(Measurement {
        elapsed_ms,
        observed_at_unix_ms,
    })
}

async fn proxy(input: Input, target: String) -> Result<Measurement, String> {
    const INACTIVE: &str = "Via-proxy ping requires the selected profile revision to be active.";
    let origin = origin(&target).map_err(|_| Error::InvalidOrigin.to_string())?;
    let launch = crate::launcher::bootstrap;
    let status = client::execute(Request::Observe, launch)
        .await
        .map_err(|error| {
            if error == Error::Unavailable {
                INACTIVE.into()
            } else {
                error.to_string()
            }
        })?;
    let profile = input.profile.ok_or(INACTIVE)?;
    if status.phase != Phase::Connected || status.profile != Some(profile) {
        return Err(INACTIVE.into());
    }
    let generation = status.generation;
    let result = client::execute(
        Request::ProfileCheck {
            origin,
            profile,
            generation,
        },
        launch,
    )
    .await
    .map_err(|error| {
        if matches!(
            error,
            Error::Lifecycle(moth_core::lifecycle::Fault::Conflict)
        ) {
            INACTIVE.into()
        } else {
            error.to_string()
        }
    })?;
    if result.profile != Some(profile) || result.generation != generation {
        return Err(INACTIVE.into());
    }
    let check = result
        .observations
        .and_then(|v| v.check)
        .ok_or("No check result was returned.")?;
    if check.outcome != CheckOutcome::Reachable {
        return Err(format!("HTTPS check failed ({:?}).", check.outcome));
    }
    Ok(Measurement {
        elapsed_ms: check.elapsed_ms.ok_or("No elapsed time was returned.")?,
        observed_at_unix_ms: check.observed_at_unix_ms,
    })
}

async fn resolve(
    host: String,
    port: u16,
    deadline: Instant,
    cancel: &mut oneshot::Receiver<()>,
) -> Result<Vec<SocketAddr>, String> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    // The OS resolver can block beyond the deadline. Run it in an owned
    // subprocess so cancellation can terminate and reap the blocking call.
    let mut helper =
        Command::new(std::env::current_exe().map_err(|_| "Cannot find Moth DNS helper.")?);
    helper
        .arg("__resolve")
        .arg("--")
        .arg(host)
        .arg(port.to_string());
    let output = run_helper(helper, deadline, cancel, "Cannot launch Moth DNS helper.").await?;
    let addresses: Vec<_> = output
        .stdout
        .lines()
        .filter_map(|line| line.parse().ok())
        .collect();
    if !output.success || addresses.is_empty() {
        return Err("Could not resolve the saved server.".into());
    }
    Ok(addresses)
}

pub(crate) fn resolve_helper(host: String, port: u16) -> io::Result<()> {
    use io::Write;
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for address in (host.as_str(), port).to_socket_addrs()?.take(64) {
        writeln!(out, "{address}")?;
    }
    Ok(())
}

async fn icmp(
    address: IpAddr,
    deadline: Instant,
    cancel: &mut oneshot::Receiver<()>,
) -> Result<u64, String> {
    let mut helper = if cfg!(target_os = "macos") {
        Command::new(if address.is_ipv4() {
            "/sbin/ping"
        } else {
            "/sbin/ping6"
        })
    } else {
        let mut cmd = Command::new("ping");
        if address.is_ipv6() {
            cmd.arg("-6");
        }
        cmd
    };
    helper
        .env("LC_ALL", "C")
        .args(["-n", "-c", "1"])
        .arg(address.to_string());
    let output = run_helper(helper, deadline, cancel, "ICMP helper is unavailable.").await?;
    echo_result(output)
}

fn echo_result(output: HelperOutput) -> Result<u64, String> {
    if output.success
        && let Some(ms) = echo_ms(&output.stdout)
    {
        return Ok(ms);
    }
    if output.stderr.contains("Permission denied")
        || output.stderr.contains("Operation not permitted")
    {
        return Err("ICMP permission denied.".into());
    }
    Err("No ICMP echo reply.".into())
}

fn echo_ms(output: &str) -> Option<u64> {
    let (_, elapsed) = output.split_once("time=")?;
    let ms: f64 = elapsed.split_whitespace().next()?.parse().ok()?;
    (ms.is_finite() && ms >= 0.0).then(|| ms.round() as u64)
}

struct HelperOutput {
    success: bool,
    stdout: String,
    stderr: String,
}

async fn run_helper(
    mut command: Command,
    deadline: Instant,
    cancel: &mut oneshot::Receiver<()>,
    unavailable: &'static str,
) -> Result<HelperOutput, String> {
    if !matches!(cancel.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
        return Err("Cancelled.".into());
    }
    if Instant::now() >= deadline {
        return Err("Timed out.".into());
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command.spawn().map_err(|error| {
        if error.kind() == io::ErrorKind::PermissionDenied {
            "Helper execution permission denied."
        } else {
            unavailable
        }
    })?;
    let mut stdout = child
        .stdout
        .take()
        .expect("piped stdout")
        .take(OUTPUT_LIMIT);
    let mut stderr = child
        .stderr
        .take()
        .expect("piped stderr")
        .take(OUTPUT_LIMIT);
    let mut output = Vec::new();
    let mut diagnostics = Vec::new();
    let result = tokio::select! {
        biased;
        _ = cancel => Err("Cancelled."),
        _ = tokio::time::sleep_until(deadline) => Err("Timed out."),
        result = async {
            tokio::try_join!(
                stdout.read_to_end(&mut output),
                stderr.read_to_end(&mut diagnostics),
            ).map_err(|_| "Cannot read helper output.")?;
            child.wait().await.map_err(|_| "Cannot reap measurement helper.")
        } => result,
    };
    match result {
        Ok(status) => Ok(HelperOutput {
            success: status.success(),
            stdout: String::from_utf8_lossy(&output).into_owned(),
            stderr: String::from_utf8_lossy(&diagnostics).into_owned(),
        }),
        Err(error) => {
            // kill waits for the child to exit. If the child already exited, wait also
            // handles the race and completes the same ownership obligation.
            if child.kill().await.is_err() && !matches!(child.try_wait(), Ok(Some(_))) {
                return Err("Cannot reap measurement helper.".into());
            }
            Err(error.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn tcp_loopback_records_an_injected_timestamp() {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let (_stop, cancel) = oneshot::channel();
        let timestamp = Duration::from_millis(12345);
        let measurement = direct(
            "127.0.0.1".into(),
            listener.local_addr().unwrap().port(),
            Method::Tcp,
            cancel,
            BUDGET,
            || SystemTime::UNIX_EPOCH + timestamp,
        )
        .await
        .unwrap();
        assert_eq!(measurement.observed_at_unix_ms, 12345);
        assert!(Duration::from_millis(measurement.elapsed_ms) < BUDGET);
        listener.accept().await.unwrap();
    }

    #[test]
    fn echo_reports_the_reply_rtt_or_a_sanitized_failure() {
        let mut output = HelperOutput {
            success: true,
            stdout: "64 bytes from 127.0.0.1: icmp_seq=0 ttl=64 time=12.551 ms".into(),
            stderr: String::new(),
        };
        assert_eq!(echo_result(output), Ok(13));
        output = HelperOutput {
            success: false,
            stdout: String::new(),
            stderr: "/sbin/ping: 127.0.0.1: Operation not permitted".into(),
        };
        assert_eq!(echo_result(output), Err("ICMP permission denied.".into()));
    }

    #[tokio::test]
    async fn stalled_helper_is_reaped_after_deadline() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("pid");
        let mut helper = Command::new("/bin/sh");
        helper
            .args([
                "-c",
                r#"printf '%s' "$$" > "$1"; exec /bin/sleep 60"#,
                "fixture",
            ])
            .arg(&pid_file);
        let (_stop, mut cancel) = oneshot::channel();
        let advance_after_start = async {
            wait_for_pid(&pid_file).await;
            tokio::time::pause();
            tokio::time::advance(BUDGET).await;
        };
        let (result, ()) = tokio::join!(
            run_helper(
                helper,
                Instant::now() + BUDGET,
                &mut cancel,
                "Missing helper."
            ),
            advance_after_start,
        );
        assert_eq!(result.err().as_deref(), Some("Timed out."));
        assert_reaped(&pid_file);
    }

    #[tokio::test]
    async fn cancelled_helper_is_reaped() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("pid");
        let mut helper = Command::new("/bin/sh");
        helper
            .args([
                "-c",
                r#"printf '%s' "$$" > "$1"; exec /bin/sleep 60"#,
                "fixture",
            ])
            .arg(&pid_file);
        let (stop, mut cancel) = oneshot::channel();
        let cancel_when_started = async {
            wait_for_pid(&pid_file).await;
            stop.send(()).unwrap();
        };
        let (result, ()) = tokio::join!(
            run_helper(
                helper,
                Instant::now() + BUDGET,
                &mut cancel,
                "Missing helper."
            ),
            cancel_when_started,
        );
        assert_eq!(result.err().as_deref(), Some("Cancelled."));
        assert_reaped(&pid_file);
    }

    async fn wait_for_pid(pid_file: &std::path::Path) {
        tokio::time::timeout(Duration::from_secs(3), async {
            while std::fs::read_to_string(pid_file)
                .unwrap_or_default()
                .is_empty()
            {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
    }

    fn assert_reaped(pid_file: &std::path::Path) {
        let pid: u32 = std::fs::read_to_string(pid_file).unwrap().parse().unwrap();
        let status = std::process::Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
    }
}
