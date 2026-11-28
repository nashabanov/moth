# Design

## Context

Transport already distinguishes absence, refused connection, unsafe endpoint and loss of a mutation reply. The Xray adapter checks listener and established-socket ownership for readiness. Its existing EndpointConflict category covers both failed inspection and inconclusive records. An early child exit can also occur before attribution runs.

## Goals / Non-Goals

Give the user enough evidence to choose the next local check while preserving ambiguity about any surviving proxy. This change covers operator-assisted recovery. Automatic takeover requires a separate design with identity bound to the release operation.

## Decisions

- Keep daemon reachability in transport. Reuse the existing bounded startup handoff, peer checks, stderr diagnostics and nonzero transport exit. Never synthesize a Disconnected snapshot or replay a submitted mutation after a lost reply.
- Collect any new listener evidence inside the Xray adapter using bounded, cancellable effects in the existing readiness or startup budget. A positive observation of an existing listener before starting the child can establish port occupancy at that instant. Skip launch in that case. Absence is transient: the normal owned-child readiness test still decides success. A helper failure, missing record, or child exit alone cannot establish port occupancy. If a child exits first, preserve the exit diagnosis unless independent evidence supports the port conflict.
- Express the distinction in typed results. Keep raw PID and socket observations local to the adapter. Review wire encoding before adding a fault value: older supported peers must receive a compatible coarse failure. Preserve existing JSON snapshot versions and transport-error exit behavior. An older peer returning an ambiguous category receives conservative guidance.
- Document separate read-only checks of the private runtime endpoint and configured loopback port, how to verify which service owns them and how to confirm recovery with ordinary up and status. If ownership remains uncertain, leave the resource in place and escalate to the operator responsible for that service. A PID, filename, free advisory lock or executable name alone cannot authorize cleanup.

## Recovery evidence and decisions

- During 18 pauses of 1, 5 and 9 seconds the local proxy stayed ready while the previous check remained visible. Show local readiness, last destination result with its completion time, and current check progress independently. Display elapsed age from the completion timestamp; if a client clock makes age indeterminate, display the timestamp. A traffic sample or advancing wall clock cannot refresh reachability evidence. [Pause trials](../archive/2026-11-28-macos-sleep-network-changes/short-pauses/findings.md)
- An admitted check survived the initiating CLI exit. The controller owns a generation-scoped pending indication from admission through completion or cancellation. A concurrent request gets an actionable check-in-progress diagnostic. Down and switch can settle it; late completions must match the admitted operation and generation. Clear pending and publish the outcome together. After a timeout, the older origin attempted a 503 only after a new check succeeded. Both proxy modes retained the newer timestamp in five subsequent samples. Preserve that behavior. [Late response trace](../archive/2026-11-28-macos-sleep-network-changes/origin-failures/late-response.jsonl) Preserve existing JSON and IPC consumers through a compatible observation extension; clients talking to older daemons represent missing progress as unknown. [Client lifecycle trials](../archive/2026-11-28-macos-sleep-network-changes/client-lifecycle/report.md)
- The same proxy carried a successful request to one destination while another returned 503. Keep the destination private in shared views. Describe response, connection and timeout as outcomes of a single check. A response category alone cannot distinguish a redirect from an HTTP server error, and a connection failure alone cannot establish a certificate problem. [Origin comparisons](../archive/2026-11-28-macos-sleep-network-changes/origin-failures/README.md)
- An explicit recheck confirmed peer recovery with the existing local engine across 32 cycles. Offer a fresh check after the path recovers. Neither a single failed request nor the measured loopback timings justify automatic restart, automatic checks or a new timeout.
- Physical sleep is deferred to a hardware acceptance scenario in the session-observations delta. Record it as unverified until a real sleep/wake trial can distinguish a pre-sleep request from a fresh request after wake.

## Risks / Trade-offs

A listener can change between inspection and retry. Describe the observed condition and repeat readiness on every attempt. A concurrent startup may create a temporarily unreachable socket: preserve the existing handoff interval and distinguish persistent refusal from unsafe metadata. Inspection must settle helpers within the existing shutdown contract, including cancellation during partial acquisition.
