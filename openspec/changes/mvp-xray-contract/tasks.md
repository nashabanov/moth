# Tasks

## 1. Configuration, staged launch and readiness

- [ ] 1.1 Verify config acceptance for loopback SOCKS5 and HTTP, raw VLESS/Trojan and the supported REALITY, Vision and XHTTP/TLS packet-up configurations. Cover a non-loopback listener or unsupported combination with a sanitized rejection.
- [ ] 1.2 Exercise the gated runner using a synthetic engine. Confirm preflight acknowledgement precedes launch, cancellation before permission releases its snapshot, and successful local readiness requires the owned listener, accepted socket and protocol response. Verify a foreign listener survives rejection.

## 2. Observation effects

- [ ] 2.1 Correlate adapter checks for SOCKS5 and HTTP proxy selection, TLS verification, redirects, total timeout and 2xx latency with existing fixture coverage. Cover a missing effect-level assertion locally and record which installed-engine cases the root agent will run.
- [ ] 2.2 Exercise reordered sampler columns, zero counts, wrong PID and missing or malformed rows. Assert optional bytes for each outcome and run the existing timeout and cancellation test to verify helper reaping.

## 3. Handoff

- [ ] 3.1 For any exposed defect, run a failing package regression before fixing it and rerun it afterwards. Pass `cargo test --locked -p moth-xray`; give the integrator the package result and the installed-engine peer and dashboard cases needed to verify the combined binary.
