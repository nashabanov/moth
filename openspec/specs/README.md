# Moth specifications

Choose a contract by the observable behavior. The test links identify where
to start verification. Hardware and installed-engine checks require separate
evidence. See [development](../../docs/development.md) for prerequisites.

## Sessions and profiles

| Specification | What to verify | Test entry point |
| --- | --- | --- |
| [Connection profiles](connection-profiles/spec.md) | Atomic edits, import compatibility, revision pinning and switches | [Catalog and peer fixtures](../../tests/profiles.rs) |
| [Connection lifecycle](connection-lifecycle/spec.md) | Startup, listener ownership, cancellation and release | [Model](../../crates/moth-core/src/lifecycle.rs), [engine gates](../../crates/moth-xray/src/engine/gated_tests.rs) |
| [Daemon control](daemon-control/spec.md) | Shared ownership, private requests, status and shutdown | [Status format](../../crates/moth-transport/src/ipc.rs), [daemon CLI](../../tests/daemon_cli.rs), [process tests](../../tests/foreground.rs) |
| [Profile latency](profile-latency/spec.md) | Which revision and proxy perform a check | [Named verification workflow](../../tests/profiles.rs) |
| [Session observations](session-observations/spec.md) | Pending checks, outcomes, timestamps and stale results | [Check admission](../../crates/moth-core/src/controller.rs), [verification](../../crates/moth-daemon/src/verification.rs) |
| [Connection logs](connection-logs/spec.md) | Retention, safe events and attribution by attempt | [History](../../crates/moth-daemon/src/history.rs), [failed lookups](../../tests/terminal_surface.rs) |

## Interfaces and platform

| Specification | What to verify | Test entry point |
| --- | --- | --- |
| [CLI presentation](cli-presentation/spec.md) | Commands, output streams and exit codes | [Help and pipes](../../tests/terminal_surface.rs) |
| [Terminal dashboard](terminal-dashboard/spec.md) | Selection, keyboard actions and passive refresh | [Terminal workflows](../../tests/editor.rs), [dashboard](../../crates/moth-tui/src/lib.rs) |
| [User diagnostics](user-diagnostics/spec.md) | Safe explanations and next actions | [Invalid inputs](../../tests/terminal_surface.rs), [lost replies](../../tests/daemon_cli.rs) |
| [macOS menu bar](macos-menu-bar/spec.md) | Shared state, latency and companion controls | [Menu tests](../../tests/menu/), [verification guide](../../docs/menu-testing.md) |
| [macOS system VPN](macos-system-vpn/spec.md) | Enrollment, dual-stack forwarding and restoration | [Tunnel CLI](../../tests/tunnel_cli.rs), [helper tests](../../crates/moth-tunnel-helper/tests/macos/) |
| [macOS platform acceptance](macos-platform-acceptance/spec.md) | Conditions for claiming support on a specific build | [Rig evidence](../../crates/moth-tunnel-helper/tests/macos/RIG.md) |

## Reading a result

A profile revision identifies saved input. A generation identifies a session.
A verification attempt has its own outcome and completion time. Compare all
three when a check overlaps an edit or a switch.

[Active changes](../changes/) describe work under review. The [roadmap](../../docs/roadmap.md)
tracks planned capabilities. [Platform studies](../../docs/research.md)
document results for their particular fixtures.
