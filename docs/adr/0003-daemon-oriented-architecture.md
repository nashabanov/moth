# Daemon-oriented architecture

Accepted.

## Context

CLI invocations end while a connection may need to stay alive.

## Decision

Place session authority in an independent daemon accessed over a Unix domain socket. Foreground supervision is the first test host.

## Consequences

All clients observe one owner. IPC framing, persistence and restart reconciliation need separate design.
