# Moth

A terminal-first network client for macOS. Moth will supervise an external Xray-core process and expose connection state to local clients. The repository currently contains a dependency-free Rust bootstrap and a proposed first slice.

With stable Rust and rustfmt available, run `cargo fmt --check`, `cargo build --locked` and `cargo test --locked`. The project declares its Rust toolchain in mise.toml. Xray is only needed for future engine contract tests and runtime use.

Start with the [product baseline](docs/baseline.md), [decision records](docs/adr), [foreground connection proposal](openspec/changes/foreground-connection/proposal.md) and [research plan](docs/research.md). Review proposed behavior before implementing tasks. Run `openspec validate foreground-connection --strict` to check the change.
