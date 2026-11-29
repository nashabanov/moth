# Planned post-MVP work

## 1. Implementation proposal

- [ ] 1.1 Review the product scenarios and record the five platform and delivery decisions listed in design.md in a separate implementation proposal.
- [ ] 1.2 Specify how the shared diagnostic owner admits an isolated check of the active revision, releases temporary resources on failure or cancellation and exposes the detailed result in a terminal. Review compatibility with the existing active-profile ping contract.

## 2. Status item and profile actions

- [ ] 2.1 Start with failing state-transition tests for the six icon states, captured profile identity, missing and historical latency, and recovery after loss of control. Implement the menu presentation until those tests pass.
- [ ] 2.2 Render the native icon and menu. Verify all six states in light and dark appearances on macOS and confirm ordinary operation has no main window or Dock icon.
- [ ] 2.3 Drive the catalog and lifecycle actions with failing two-profile tests first. Verify selection connects, switches or preserves the current generation, catalog edits refresh the menu, and Disconnect follows daemon state.

## 3. Terminal actions and acceptance

- [ ] 3.1 Test terminal handoff before wiring Open in Terminal and Run Diagnostics. Verify the TUI opens interactively, diagnostics is disabled without an active profile and launch errors produce sanitized guidance.
- [ ] 3.2 Exercise isolated diagnostics against a loopback fixture. Verify terminal results on success and failure, continued traffic on the original listener and cleanup of diagnostic resources.
- [ ] 3.3 Run the cross-client and relaunch scenarios on macOS. Observe the same daemon generation from CLI and TUI across companion exit, confirm bidirectional updates and check that passive refresh issues no probe.
- [ ] 3.4 Review dependency boundaries and verify that lifecycle, diagnostics and reachability checks each retain their shared owner. Run `cargo fmt --check`, `cargo build --locked` and `cargo test --locked`.
