# Tasks

## 1. Verify dashboard behavior

- [x] 1.1 Exercise profile reorder, removal and activation using two distinct stable IDs. Assert the command targets the selected ID after reordering and no mutation follows removal until a new selection.
- [x] 1.2 Exercise Enter and d across the phases in design.md. Script repeated keys during an admitted action, a lost reply, a fresh observation and quit. Assert the resulting commands and verify passive refresh sends only observe. For a behavioral failure run the failing case before its smallest crate-local fix.
- [x] 1.3 Run the TestBackend render cases with explicit times. Verify local readiness, last result and timestamp, current check progress, and timestamped traffic with unavailable counts or discontinuity. Add assertions where a contract lacks coverage and confirm unavailable, incompatible and stale selections show actionable text.

## 2. Hand off to integration

- [x] 2.1 Run `cargo test --locked -p moth-tui`. Give the integration owner the branch revision, passing test names and the PTY cases from design.md, including terminal restoration and continued daemon ownership after quit.

## Verification

- **1.1** `selected_id_survives_reorder_and_removal_requires_new_selection` verifies that Enter targets the same ID after reordering and requires a new selection after removal.
- **1.2** `enter_and_down_follow_the_latest_observed_phase` covers start, switch, stop, busy and offline decisions. `uncertain_and_conflicting_actions_require_fresh_state` exercises initial refresh, navigation, repeated keys, lost and conflicting replies, a fresh observation and quit. The production refresh decision dispatches `Request::Observe` and reads the catalog.
- **1.3** `render_check_progress_separately_from_the_last_result_and_local_readiness` and `render_older_observation_without_check_progress` retain the timestamped result during a pending check, across clock skew and when progress is unavailable. `render_timestamped_traffic_distinguishes_missing_counts_from_zero` verifies timestamps, discontinuity and local readiness during a destination failure. `render_guidance_for_unavailable_incompatible_and_stale_selection` failed first on missing compatibility guidance and passed after adding actionable compatibility and selection text.
- **2.1** All seven tests passed with `cargo test --locked -p moth-tui`. Package Clippy passed with `cargo clippy --locked -p moth-tui --all-targets -- -D warnings`. The integration owner received the unstaged changes on branch `mvp-tui-contract` at base `4c855c9d6cc61d137567f8712de6846cc567f95e`, plus the PTY cases for terminal restoration on quit and interrupt, verified daemon absence and continued daemon ownership after quit.
