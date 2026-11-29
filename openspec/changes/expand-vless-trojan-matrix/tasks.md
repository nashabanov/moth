# Tasks

## 1. Establish the coverage inventory

- [ ] 1.1 Pin the reference exporter revisions listed in the design. Compare VLESS and Trojan field by field against the existing 28 cases. Record scheme, aliases, defaults, applicable transports and security, corresponding Xray field and a synthetic link for each encoding.
- [ ] 1.2 Mark new rows as candidates. Classify legacy and engine-rejected combinations separately, with a reproduction command or a specific trial still required. Identify additional exporter settings discovered beyond the extension table and account for each in the matrix before closing the change.

## 2. Implement and verify each option family

For each task below, run a failing observable test first. Implement the URI mapping and corresponding self-contained JSON validation, then run the targeted tests. Extend the peer fixture and README matrix in the same task. Record evidence against Xray 26.11.9 for each supported combination.

- [ ] 2.1 Add custom VLESS IDs and encryption strings. Verify matching and mismatched credentials, existing UUID/Vision behavior, and percent-encoded Trojan passwords.
- [ ] 2.2 Cover gRPC security and mode combinations and WebSocket early-data encodings. Check selected mode, authority, header and payload at the peer and preserve existing path queries.
- [ ] 2.3 Cover inline XHTTP options including split downloads. Exercise both endpoints, numeric bounds, unknown or duplicate nested keys and external references.
- [ ] 2.4 Cover TLS fingerprints, ALPN, certificate names, inline ECH and REALITY verification keys. Assert generated fields and negotiated behavior, including failure against the wrong peer.
- [ ] 2.5 Cover explicit plaintext, raw headers, mKCP and inline FinalMask variants using compatible peers. Verify omitted security keeps each protocol's prior behavior and failed secure connections cannot fall back to plaintext.
- [ ] 2.6 Resolve every remaining exporter row from the inventory. Record a fixture for each supported mapping, an evidenced reason for each exclusion, and prerequisites and pass criteria for any unverified trial.

## 3. Verify catalog and release behavior

- [ ] 3.1 Exercise edit, save and named activation through the normal entry points. Check mixed valid/invalid edits, conflicting aliases and malformed nested objects preserve the accepted revision and omit secrets from diagnostics. Reopen and activate existing pinned profiles.
- [ ] 3.2 Run the original 28 peer cases and the expanded matrix with the ignored local_xray_peers test. Record the environment, command, observed forwarding and release of listeners and children on success and failure. Reconcile every advertised README row with the recorded result.
- [ ] 3.3 Run cargo fmt --check, cargo build --locked, cargo test --locked and python3 scripts/check-workspace.py.
