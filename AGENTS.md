# Working on Moth

Write code, documentation and comments in English. Review proposed OpenSpec changes before implementing product behavior. Keep workspace dependencies within the boundaries defined in openspec/adr/0005-workspace-boundaries.md. Add dependencies for a current implementation need.

Keep state transitions pure and put clocks, processes and probes at explicit effect boundaries. Use Rust types to represent session identity, readiness and outstanding ownership. Prefer safe Rust. Document the necessity and safety invariants of any unavoidable unsafe operation.

Give each process and resource one accountable owner. Specify deadlines, cancellation, retries and partial cleanup for each lifecycle change. Surface failures with actionable, sanitized diagnostics. Keep raw configuration, credentials, subscription contents and unsanitized engine output out of logs.

Use test-driven development (TDD) for behavior changes and bug fixes. Start with a test that expresses one observable contract and run it to confirm it fails for the expected reason. Write the smallest implementation that passes the test, then refactor with the suite green. Test lifecycle transitions directly with deterministic event sequences.

Run cargo fmt --check, cargo build --locked and cargo test --locked. Use synthetic fixtures and loopback services for baseline testing. Keep privileged investigations separate from routine tests.

Record the environment, failure trigger, independent observation and verified cleanup for each platform experiment. When a trial is deferred, move its prerequisites and pass criteria into an acceptance spec and mark it unverified. Preserve measured results and reproducible commands when archiving the study. See the [Moth platform research skill](.agents/skills/moth-platform-research/SKILL.md).

## Commit messages

Use Conventional Commits. Write the subject in English as `type: description` or `type(scope): description`. Use a concise imperative phrase describing the change, for example `feat: supervise foreground Xray sessions` or `fix(controller): retain ownership during shutdown`.

Choose the type by the primary purpose of the commit. Use `feat` for new behavior, `fix` for bug fixes, `docs` for documentation, `test` for tests, `refactor` for restructuring, `perf` for performance improvements, `build` for build or dependency changes, `ci` for CI changes and `chore` for routine maintenance. Mark breaking changes with `!` before the colon or a `BREAKING CHANGE:` footer describing the impact.
