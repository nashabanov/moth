# Tasks

## 1. Configuration, staged launch and readiness

- [x] 1.1 Verify config acceptance for loopback SOCKS5 and HTTP, raw VLESS/Trojan and the supported REALITY, Vision and XHTTP/TLS packet-up configurations. Cover a non-loopback listener or unsupported combination with a sanitized rejection.
- [x] 1.2 Exercise the gated runner using a synthetic engine. Confirm preflight acknowledgement precedes launch, cancellation before permission releases its snapshot, and successful local readiness requires the owned listener, accepted socket and protocol response. Verify a foreign listener survives rejection.

## 2. Observation effects

- [x] 2.1 Correlate adapter checks for SOCKS5 and HTTP proxy selection, TLS verification, redirects, total timeout and 2xx latency with existing fixture coverage. Cover a missing effect-level assertion locally and record which installed-engine cases the root agent will run.
- [x] 2.2 Exercise reordered sampler columns, zero counts, wrong PID and missing or malformed rows. Assert optional bytes for each outcome and run the existing timeout and cancellation test to verify helper reaping.

## 3. Handoff

- [x] 3.1 For any exposed defect, run a failing package regression before fixing it and rerun it afterwards. Pass `cargo test --locked -p moth-xray`; give the integrator the package result and the installed-engine peer and dashboard cases needed to verify the combined binary.

## Verification record

| Scenario | Package evidence |
| --- | --- |
| Checked startup | `accepts_supported_inbound_and_outbound_combinations` covers SOCKS and HTTP loopback with raw VLESS, raw Trojan, REALITY, Vision and XHTTP/TLS packet-up, plus a sanitized rejection for XHTTP with Vision. `accepts_only_explicit_local_socks_and_self_contained_clients` covers wildcard-listener and credential-file rejection. |
| Gated launch and attributable readiness | `gated_preflight_cancel_releases_the_unlaunched_snapshot` verifies exact validated bytes, acknowledgement before launch, and release on cancellation. `gated_owned_readiness_waits_for_the_expected_protocol_response` exercises SOCKS and HTTP against the owned synthetic engine. `ownership_requires_both_listener_and_accepted_socket_records` denies readiness with either record missing. `gated_launch_rejects_a_foreign_listener_and_leaves_it_serving` verifies the listener survives rejection. |
| Explicit HTTPS check | `https_checks_use_connect_or_remote_dns_through_the_selected_proxy` observes the HTTP CONNECT authority and the SOCKS5 domain in loopback handshakes. Both rejected tunnels produce a connection failure without latency. |
| Optional traffic samples | `sample_columns_are_resolved_by_name_and_pid` distinguishes reordered nonzero counts and valid zero from wrong PID and absent or malformed evidence. `timeout_and_stop_reap_the_sample_helper` covers timeout and cancellation. |

`cargo fmt --check` and `cargo build --locked -p moth-xray` passed. On macOS, `cargo test --locked -p moth-xray` passed all 12 tests using synthetic records and loopback services with local sockets and process inspection enabled. The contract tests passed against the existing behavior. No product defect was exposed.

Installed Xray 26.11.9 coverage is assigned to the root integrator:

- `cargo test --locked --test profiles local_xray_peers -- --ignored` runs the controlled TLS, REALITY, Vision and XHTTP/TLS packet-up peer exchanges and verifies listener cleanup.
- `cargo test --locked --test profiles dashboard_http_and_observation_workflow -- --ignored` verifies successful HTTPS checks through SOCKS5 and HTTP, 2xx latency, TLS trust and rejection, redirect rejection, check timeout with local readiness intact, process-scoped traffic, and dashboard switch and cleanup.
