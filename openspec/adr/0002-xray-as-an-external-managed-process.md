# Xray as an external managed process

Accepted.

## Context

Protocol development and engine releases have an independent lifecycle.

## Decision

Supervise the official system-installed Xray-core binary as a child. Keep Rust in the control plane. Exclude forks and Go FFI.

## Consequences

Installation and version compatibility become explicit preconditions. A managed runtime may follow compatibility research.
