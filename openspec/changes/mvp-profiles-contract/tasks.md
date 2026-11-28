# Tasks

## 1. Profile input

- [ ] 1.1 Exercise manual JSON import and reopen using the existing Store API. Check saved bytes, directory, ID and revision, and verify that deleting the entry leaves a previously resolved Input usable.
- [ ] 1.2 Confirm VLESS raw TLS, REALITY with Vision, and XHTTP/TLS packet-up resolve to checked SOCKS5 Xray inputs. Exercise a duplicate security parameter and verify the sanitized error and unchanged catalog.

## 2. Subscription revisions

- [ ] 2.1 Cover a plain 3x-ui-style fixture and its reordered Base64 form at parse and publish. Verify stable IDs, deduplication, skipped counts and preservation of unrelated manual profiles.
- [ ] 2.2 Exercise a malformed trailing entry and publication after a newer refresh or source removal. Reopen the store after each failure and assert exact membership, preserved committed revision, and absence of the synthetic credential from diagnostics.

## 3. Handoff

- [ ] 3.1 Reuse existing tests where sufficient and add missing crate-local assertions. For any behavior fix, run the regression test red before editing production code and green afterwards. Pass `cargo test --locked -p moth-profiles` and give the root integrator the test names, result and remaining cross-crate cases.
