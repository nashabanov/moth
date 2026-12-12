# Design

## Context

The CLI launches a detached hidden `__daemon` through src/launcher.rs. The transport client already starts it for activation and verification. The daemon listener handles termination signals through Host::terminate and waits for client handlers before unlinking the socket. An ordinary Down reply confirms session cleanup only.

## Goals / Non-Goals

Support explicit, repeatable control of the current user's daemon and preserve automatic startup. Exclude persistent enable/disable settings, login services, force killing, helper removal and a new status command.

## Decisions

1. Keep the hidden entry point separate from the public nested CLI parser. Reuse the transport's five-second startup budget and 25 ms polling for an absent endpoint. Probe a verified peer with a bounded daemon-control handshake that distinguishes serving from terminating. A successful spawn or a disconnected session snapshot alone cannot establish readiness. Reuse the existing activation path after profile confirmation.
2. Negotiate support before sending a shutdown request on the same verified connection. An incompatible peer gets upgrade guidance. Never fall back to PID signalling, socket deletion or automatic mutation replay. For shutdown, treat a missing endpoint as stopped only if no owner holds the runtime lock. Bound ambiguous startup races by the connection deadline.
3. Return negotiated shutdown streams to the listener through its bounded set of request handlers. Serialize admission closure with work acceptance, share one drain across signals and concurrent callers, and retain the operation if callers disconnect. Reuse Host::terminate for proxy, verification and tunnel cleanup. Keep deadlines in the existing effect layers. On incomplete release retain ownership and allow inspection and explicit retry of outstanding cleanup.
4. Transfer accepted shutdown streams to the listener before joining ordinary handlers. Otherwise a handler waiting for unlink would deadlock the join. After successful cleanup, stop accepting, bound ordinary handler completion by DRAIN_TIME, release the checked endpoint and lock, then send bounded completion replies over retained streams and exit. Report release errors. A lost reply leaves the result uncertain. Cap the client wait by the combined connection, cleanup, handler drain and reply budgets.

## Risks / Trade-offs

- A fresh daemon can start immediately after release. Completion refers to the instance that accepted shutdown. Never resend shutdown to a successor.
- Older installations lack the new handshake. Document that the old owner must be stopped using its existing management procedure before switching versions. Rollback likewise starts with a clean shutdown.
- Synthetic tests cover tunnel ownership. Live macOS restoration remains unverified until separately exercised under the existing platform acceptance procedure.
