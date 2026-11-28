# Design

## Context

The CLI and dashboard call `client::execute(Request, launch)`. The daemon receives complete requests through the server module. The codec in `ipc.rs` owns the wire projections of core values.

## Goals / Non-Goals

Freeze the public client/server interfaces and accepted wire forms at the common starting revision. The daemon agent owns dispatch and deadlines for admitted operations. The integration agent owns binary compatibility tests and shared fixtures.

## Decisions

| Command | Request version | Success status version |
| --- | --- | --- |
| Raw up, status, down | 1 | 1 |
| Profile up, switch | 2 | 1 |
| Check, observe | 3 | 3 |

Every reply uses the v1 outer envelope. Exercise pinned UUID, positive revision, working-directory bytes and the opaque input body. Invalid identities, relative directories, bodies over the core input limit and headers over 64 KiB fail before dispatch. Keep request origin on its existing request-only path. Retain omitted progress and optional fault-detail compatibility for older peers.

Use the crate's fixed legacy frames for interoperability. Use a Unix socket pair with a peer that reads exactly one request and closes to test a lost reply. Status and observe report unavailability. Submitted profile mutations and checks report an unknown outcome, with no automatic replay. Only up can bootstrap an absent endpoint.

## Risks / Trade-offs

A round trip through one codec can hide identical encoder and decoder mistakes. Read fixed bytes or inspect the independently decoded header. Socket-pair tests bypass filesystem identity checks, so retain the existing private endpoint and verified release tests.
