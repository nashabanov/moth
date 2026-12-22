# Contributing to Moth

Start with the [architecture](docs/architecture.md) and the [contract for the affected behavior](openspec/specs/README.md).
Check [active proposals](openspec/changes/) before changing a workflow. Review proposed behavior in OpenSpec before implementation.

## Make a change

1. Reproduce one observable failure with a synthetic fixture. For lifecycle work, drive the model with a deterministic event sequence.
2. Run the test and confirm the expected failure. Implement the smallest fix, then refactor with the suite passing.
3. Update the affected guide and examples. Keep credentials, raw engine output and real profile data out of fixtures and reports.
4. Run the checks below from the repository root with the toolchain in [mise.toml](mise.toml).

```sh
cargo fmt --check
cargo build --locked
cargo test --locked
python3 scripts/check-workspace.py
openspec validate --all --strict
```

See [development](docs/development.md) for installed-engine and packaging tests.
Keep privileged experiments separate. Record the environment, trigger, independent
observation and verified cleanup using the [platform evidence guidelines](docs/development.md#platform-evidence).

## Submit for review

Use English for code, comments and documentation. Write an imperative Conventional
Commit subject, for example `docs: explain proxy readiness`. In the review description,
include the affected contract, checks run and any unverified platform behavior.
See [repository instructions](AGENTS.md) for ownership and safety rules.
