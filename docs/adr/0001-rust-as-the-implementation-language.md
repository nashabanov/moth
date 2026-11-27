# Rust as the implementation language

Accepted.

## Context

Session state and process handles have different lifetimes.

## Decision

Use one Rust package with Tokio for asynchronous work.

## Consequences

Ownership can be expressed in types. OS effects still require lifecycle and race tests.
