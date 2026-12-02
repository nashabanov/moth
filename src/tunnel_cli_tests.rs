use super::{Cli, Command};
use clap::Parser;

#[test]
fn tunnel_commands_parse_without_dispatching_privileged_operations() {
    for args in [
        &["moth", "tunnel", "setup"][..],
        &["moth", "tunnel", "up", "Lab Profile"],
        &["moth", "tunnel", "down"],
        &["moth", "tunnel", "uninstall"],
    ] {
        assert!(
            Cli::try_parse_from(args.iter().copied()).is_ok(),
            "{args:?}"
        );
    }
}

#[test]
fn tunnel_activation_requires_exactly_one_profile_name() {
    for args in [
        &["moth", "tunnel", "up"][..],
        &["moth", "tunnel", "up", "first", "second"],
        &["moth", "tunnel", "up", "--config", "arbitrary.json"],
    ] {
        assert!(
            Cli::try_parse_from(args.iter().copied()).is_err(),
            "{args:?}"
        );
    }
    let proxy = Cli::try_parse_from(["moth", "up", "Lab Profile"]).unwrap();
    assert!(
        matches!(proxy.command, Some(Command::Up { profile: Some(name) }) if name == "Lab Profile")
    );
}
