use super::{Stage, Store, TunnelCommand, resolve_profile};
use moth_core::lifecycle::{Phase, Process};
use moth_transport::ipc::Request;
use std::{io::ErrorKind, process::Stdio, time::Duration};
use tokio::{process::Command, time::timeout};

const MISSING: &str =
    "Tunnel helper unavailable. Install the matching Moth package and run moth tunnel setup.";

async fn companion(verb: &str, deadline: Duration) -> Result<(), String> {
    // Resolve the CLI link into its Homebrew keg. The sibling image itself
    // must still pass O_NOFOLLOW and the embedded digest check.
    let path = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .map_err(|_| MISSING)?
        .with_file_name("moth-tunnel-helper");
    let mut command = management_command(&path, verb).await?;
    let mut child = command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| {
            if err.kind() == ErrorKind::NotFound {
                MISSING
            } else {
                "Cannot start the tunnel helper. Check the Moth installation."
            }
        })?;
    let status = match timeout(deadline, child.wait()).await {
        Ok(status) => status.map_err(
            |_| "Cannot determine the helper outcome. Check the installation before retrying.",
        )?,
        Err(_) => {
            timeout(Duration::from_secs(2), child.kill())
                .await
                .map_err(
                    |_| "Cannot confirm helper exit. Inspect the installation before retrying.",
                )?
                .map_err(
                    |_| "Cannot confirm helper exit. Inspect the installation before retrying.",
                )?;
            return Err(
                "Helper request timed out. Inspect the installation before retrying.".into(),
            );
        }
    };
    installation_result(status.code())
}

fn installation_result(code: Option<i32>) -> Result<(), String> {
    match code {
        Some(0) => Ok(()),
        Some(66) => Err(MISSING.into()),
        Some(76) => Err(
            "Tunnel helper is incompatible. Run moth tunnel setup with the matching Moth package."
                .into(),
        ),
        Some(1 | 77) => Err(
            "Administrator approval was declined. Retry the command to authorize the change."
                .into(),
        ),

        _ => Err(
            "Cannot verify the helper outcome. Check the Moth installation before retrying.".into(),
        ),
    }
}

pub(super) async fn run(command: TunnelCommand) -> Result<u8, String> {
    if moth_user_paths::uid() == 0 {
        return Err("Run moth as the ordinary user who will use the tunnel.".into());
    }
    match command {
        TunnelCommand::Setup => {
            companion("setup-v1", Duration::from_secs(120)).await?;
            println!("Tunnel helper installed.");
            return Ok(0);
        }
        TunnelCommand::Uninstall => {
            companion("uninstall-v1", Duration::from_secs(120)).await?;
            println!("Tunnel helper removed.");
            return Ok(0);
        }
        TunnelCommand::Up { .. } | TunnelCommand::Down => {}
    }
    let request = if let TunnelCommand::Up { profile } = &command {
        let store = Store::discover().map_err(|_| Stage::CatalogUnavailable.description())?;
        let input = resolve_profile(&store, profile).map_err(|stage| stage.description())?;
        moth_xray::config::tunnel::prepare(&input).map_err(
            |_| "Cannot prepare this pinned profile for a tunnel. Check it in moth edit.",
        )?;
        Request::TunnelUp(input)
    } else {
        Request::TunnelDown
    };
    let status = moth_transport::client::existing_status()
        .await
        .map_err(|e| e.to_string())?;
    if let Some(state) = &status
        && !state.tunnel
        && (!matches!(state.phase, Phase::Disconnected | Phase::Failed)
            || state.process == Process::Running
            || !state.outstanding.is_empty()
            || state.cleanup_failed
            || state.switching_to.is_some())
    {
        return Err(
            "A proxy session owns the daemon. Inspect moth status and use moth down to release it."
                .into(),
        );
    }
    if !status.is_some_and(|s| s.tunnel) {
        moth_transport::tunnel::inspect().await.map_err(|e|match e.kind(){
            ErrorKind::NotFound=>MISSING,
            ErrorKind::InvalidData=>"Tunnel helper is incompatible. Run moth tunnel setup with the matching Moth package.",
            _=>"Cannot contact the protected tunnel service. Inspect the installation and retry moth tunnel setup.",
        })?;
        if matches!(request, Request::TunnelDown) {
            moth_transport::tunnel::confirm_idle().await.map_err(|_| "Cannot confirm tunnel release. Check the owning runtime and retry there. For an older helper, run moth tunnel setup.")?;
            println!("Tunnel disconnected.");
            return Ok(0);
        }
    }
    super::lifecycle(request).await
}

async fn management_command(path: &std::path::Path, verb: &str) -> Result<Command, String> {
    use std::{fs::OpenOptions, io::Seek, os::unix::fs::OpenOptionsExt};
    const DIGEST: &str =
        "Unverified helper package digest. Reinstall a CLI and helper built together.";
    let expected = option_env!("MOTH_PACKAGE_HELPER_SHA256")
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(DIGEST)?;
    let mut image = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| MISSING)?;
    let metadata = image.metadata().map_err(|_| DIGEST)?;
    if !metadata.is_file() || metadata.len() > 64 * 1024 * 1024 {
        return Err(DIGEST.into());
    }
    let digest = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .env_clear()
        .stdin(image.try_clone().map_err(|_| DIGEST)?)
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let digest = timeout(Duration::from_secs(5), digest)
        .await
        .map_err(|_| DIGEST)?
        .map_err(|_| DIGEST)?;
    if !digest.status.success()
        || digest.stdout.split(|b| *b == b' ').next() != Some(expected.as_bytes())
    {
        return Err(DIGEST.into());
    }
    image.rewind().map_err(|_| DIGEST)?;
    let operation = match verb {
        "setup-v1" => "install-protected-v1",
        "uninstall-v1" => "remove-protected-v1",
        _ => return Err(DIGEST.into()),
    };
    // Only the system interpreter sees elevated authority. Its fixed script checks
    // the staged bytes again, after the source has left the user's filesystem.
    let mut command = Command::new("/usr/bin/sudo");
    command
        .args([
            "--",
            "/usr/bin/env",
            "-i",
            "PATH=/usr/bin:/bin:/usr/sbin:/sbin",
            "/bin/sh",
            "-c",
            include_str!("install-helper.sh"),
            "moth-setup",
            expected,
            operation,
        ])
        .arg(moth_user_paths::uid().to_string())
        .stdin(image);
    Ok(command)
}

#[cfg(test)]
mod tests {
    #[test]
    fn denied_administrative_approval_has_actionable_guidance() {
        for code in [1, 77] {
            assert!(
                super::installation_result(Some(code))
                    .unwrap_err()
                    .contains("Administrator approval was declined")
            )
        }
    }
}
