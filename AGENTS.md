# Working on Moth

Write code, documentation and comments in English. Review proposed OpenSpec changes before implementing product behavior. Keep a single Cargo package with modules organized by responsibility. Add dependencies for a current implementation need.

Keep state transitions pure and put clocks, processes and probes at explicit effect boundaries. Use Rust types to represent session identity, readiness and outstanding ownership. Prefer safe Rust. Document the necessity and safety invariants of any unavoidable unsafe operation.

Give each process and resource one accountable owner. Specify deadlines, cancellation, retries and partial cleanup for each lifecycle change. Surface failures with actionable, sanitized diagnostics. Keep raw configuration, credentials, subscription contents and unsanitized engine output out of logs.

Run cargo fmt --check, cargo build --locked and cargo test --locked. Use synthetic fixtures and loopback services for baseline testing. Keep privileged investigations separate from routine tests.
