# Tasks

## 1. Verify dashboard behavior

- [ ] 1.1 Exercise profile reorder, removal and activation using two distinct stable IDs. Assert the command targets the selected ID after reordering and no mutation follows removal until a new selection.
- [ ] 1.2 Exercise Enter and d across the phases in design.md. Script repeated keys during an admitted action, a lost reply, a fresh observation and quit. Assert the resulting commands and verify passive refresh sends only observe. For a behavioral failure run the failing case before its smallest crate-local fix.
- [ ] 1.3 Run the TestBackend render cases with explicit times. Verify local readiness, last result and timestamp, current check progress, and timestamped traffic with unavailable counts or discontinuity. Add assertions where a contract lacks coverage and confirm unavailable, incompatible and stale selections show actionable text.

## 2. Hand off to integration

- [ ] 2.1 Run `cargo test --locked -p moth-tui`. Give the integration owner the branch revision, passing test names and the PTY cases from design.md, including terminal restoration and continued daemon ownership after quit.
