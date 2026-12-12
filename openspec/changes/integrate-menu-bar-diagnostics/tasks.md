# Menu bar diagnostics integration

These tasks carry forward items 3.1–3.3 from `implement-macos-menu-bar` and the diagnostic portions of the product acceptance checklist. Keep secret transfer disabled until the shared coordinator and report from `add-network-diagnostics` are integrated.

## 1. Captured input and admission

- [ ] 1.1 Review same-user secret exposure and document the authorized consumer and private transfer boundary. Verify with synthetic pins that unauthorized clients receive no input and that menu data, arguments, status and logs contain no secrets.
- [ ] 1.2 Test controller-bound retention and implement bounded handoff for the exact ready daemon instance, generation and revision. Cover deleted or replaced entries, failed switches, generation reuse, partial frames, cancellation and release of temporary resources.

## 2. Run Diagnostics

- [ ] 2.1 Test terminal handoff before wiring MB-005. Verify disabled states, stale selections, arguments with shell metacharacters, launch timeout and sanitized error guidance.
- [ ] 2.2 Connect the private terminal entry to the shared coordinator and detailed report. Verify success and failure output, continued operation after menu exit and unchanged active and inactive ping behavior.

## 3. Isolation and cleanup

- [ ] 3.1 Exercise loopback success, failure, interrupt, terminal death and deadline on macOS. Independently confirm traffic on the original listener, unchanged generation, cleanup of diagnostic resources and reporting of outstanding ownership. Record the environment, trigger, observations and cleanup.
- [ ] 3.2 Review shared ownership and dependency boundaries. Run cargo fmt --check, cargo build --locked, cargo test --locked and python3 scripts/check-workspace.py. Document MB-005 acceptance and any unverified trials.
