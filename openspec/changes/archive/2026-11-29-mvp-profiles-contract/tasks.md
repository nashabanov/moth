# Tasks

## 1. Profile input

- [x] 1.1 Exercise manual JSON import and reopen using the existing Store API. Check saved bytes, directory, ID and revision, and verify that deleting the entry leaves a previously resolved Input usable.
- [x] 1.2 Confirm VLESS raw TLS, REALITY with Vision, and XHTTP/TLS packet-up resolve to checked SOCKS5 Xray inputs. Exercise a duplicate security parameter and verify the sanitized error and unchanged catalog.

## 2. Subscription revisions

- [x] 2.1 Cover a plain 3x-ui-style fixture and its reordered Base64 form at parse and publish. Verify stable IDs, deduplication, skipped counts and preservation of unrelated manual profiles.
- [x] 2.2 Exercise a malformed trailing entry and publication after a newer refresh or source removal. Reopen the store after each failure and assert exact membership, preserved committed revision, and absence of the synthetic credential from diagnostics.

## 3. Handoff

- [x] 3.1 Reuse existing tests where sufficient and add missing crate-local assertions. For any behavior fix, run the regression test red before editing production code and green afterwards. Pass `cargo test --locked -p moth-profiles` and give the root integrator the test names, result and remaining cross-crate cases.

## Verification

| Task | Package tests | Existing root coverage |
| --- | --- | --- |
| 1.1 | `manual_json_reopens_with_execution_context_and_survives_deletion` checks a deleted source file, a reopened lookup and a captured input after catalog deletion. | `independent_clients_reopen_saved_profile` and `catalog_serializes_writers_and_preserves_captured_bytes` exercise independent CLI clients and concurrent writers. |
| 1.2 | `supported_vless_transports_reopen_as_checked_socks_inputs` and `duplicate_security_is_sanitized_and_leaves_existing_catalog_unchanged` verify saved Xray inputs and failure before mutation. | `share_link_goldens_match_strict_engine_inputs` checks the complete generated JSON. `stdin_import_is_atomic_and_private` checks CLI privacy. |
| 2.1 | `plain_and_reordered_base64_feeds_publish_the_same_profile_ids` checks both parsers, publication counts, exact membership and the manual input. | `local_https_refresh` checks the provider response path and CLI output. |
| 2.2 | `malformed_trailing_entry_leaves_the_committed_revision_intact`, `stale_publication_preserves_a_newer_revision_and_the_previous_captured_input` and `stale_publication_cannot_restore_a_removed_source_or_members` check sanitized failures and reopened state. | `local_https_refresh` exercises actual overlapping refresh and remove requests through independent clients. |

`cargo test --locked -p moth-profiles` passed all seven tests. The baseline implementation satisfied the new assertions without production changes. `cargo fmt --check` passed.

The root integrator owns the combined workspace checks, daemon switching and the real-Xray refresh-and-switch workflow. The package handoff included `local_https_refresh`, `profile_bootstrap_and_switch_keep_generation_identity` and the ignored `refresh_and_switch_workflow` with its Xray and loopback port prerequisites.
