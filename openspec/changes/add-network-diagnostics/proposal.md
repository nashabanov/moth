# Diagnose a proxy connection from measured evidence

## Why

A failed profile ping says whether one HTTPS HEAD succeeded. It gives a user investigating an outage little basis for distinguishing local startup, network, endpoint, proxy transport and destination failures. Investigating a broken profile must be possible while another client carries the user's traffic.

## What Changes

- Add one bounded, cancellable snapshot through a disposable Xray process with its own loopback endpoint. Run local and independent controls even when the tested proxy fails.
- Diagnose pinned VLESS and Trojan profiles across the entire published compatibility matrix, including supported local JSON. Coordinate release coverage with `expand-vless-trojan-matrix`, including settings and split paths.
- Record route, source, timing, visibility and missing data. Derive competing findings from saved evidence with versioned deterministic rules.
- Expose one command, a focused keyboard workspace, versioned agent JSON and a private export containing an interactive offline HTML report.
- Deliver P0 in ordered slices under one proposal so a probe, finding or privacy change has the same acceptance contract in every interface.

## Capabilities

### New Capabilities

- `network-diagnostics` covers snapshot ownership, profile fidelity, probes, observations, replay and findings.
- `diagnostic-reports` covers disclosure, the canonical report and offline interactive export.

### Modified Capabilities

- `cli-presentation` adds the diagnose entry point and its output and exit contract.
- `terminal-dashboard` adds explicit access to a focused live diagnostics workspace.

## Impact

Root command composition, profile selection, Xray adapter and terminal UI gain diagnostic entry points. Add one diagnostics library and revise ADR 0005 and its executable boundary check together. The daemon wire protocol, lifecycle commands, profile schema and ping contract retain their existing behavior. Acceptance uses synthetic peers and separately gated macOS trials. Watch, reference proxies, remote administration and packet capture require later proposals.
