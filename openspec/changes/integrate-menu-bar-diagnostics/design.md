# Active revision diagnostic handoff

## Context

The menu observes the daemon and catalog independently. Revision replacement, a delayed terminal launch and a daemon restart can each invalidate a selection. The lifecycle model already retains the original input through resource release.

## Goals / Non-Goals

Reuse the existing terminal launcher and shared diagnostic owner. Preserve the active listener through diagnostic failure. Keep the menu free of configuration, engine ownership and probe scheduling. The shared diagnostics proposal owns measurement, analysis and report generation.

## Decisions

### Terminal and isolated diagnostics

**Integration gate.** Keep the diagnostic input transfer disabled until the shared coordinator and report are integrated. Peer UID verification alone lets other processes owned by the user retrieve secrets from a removed profile. Review the consumer and authorization together before enabling any handoff. The current menu build exposes only passive observations, connection actions and TUI launch.

Pass only an absolute executable path and fixed command tokens or validated UUIDs and decimal counters to the handler. Shell-quote each argument independently. Never interpolate a name into script source. Bare moth opens the TUI. A private terminal entry takes instance, generation and ProfileRef. Bound launch acknowledgement to ten seconds, reap the launcher on timeout and offer manual guidance on denial or ambiguity. Never replay a launch.

Pair an immutable Input with its controller at acquisition, promote it with the winning controller and drop it on release. A failed candidate cannot overwrite a survivor. A verified terminal client requests the exact ready pin under daemon admission. Clone the pin under lock, release the lock before I/O and transfer over a dedicated private bounded exchange with existing input limits and two-second frame deadlines. Reject incomplete transfers before starting work. This extends daemon control for the companion only. Ordinary named diagnosis remains daemon-independent. Review authorization before enabling transfer. A matching UID and public session identifiers alone do not authenticate the intended diagnostic consumer.

After admission, the terminal hands the pin privately to the shared moth-diagnostics coordinator from add-network-diagnostics. A later switch cannot retarget it. Use its private controller, fresh loopback port excluding the serving port, 45-second work budget and one port retry after confirmed collision and release. Interrupt, terminal loss or deadline stops acquisition. The coordinator drains late arrivals, helpers, child, sockets and files with one bounded cleanup retry within a five-second reserve. Parent pipe EOF triggers the same cancellation. Report outstanding kinds and safe next checks on partial cleanup. Never stop the live session. Companion exit after handoff leaves the terminal in charge.

Render the shared detailed terminal report after drain, including findings, failed stages and cleanup. Completed investigations exit 0 even for network failures, operational failures and deadline exit 1, controlled interrupt exits 130. Pre-admission mismatch offers refresh guidance. Ordinary ping retains its ready-listener reuse and inactive isolation. Ship Run Diagnostics only with the shared coordinator and report available.

## Risks / Trade-offs

- Another process owned by the same user could retrieve a removed profile through an unrestricted read. Keep transfer disabled until the consumer and authorization have been reviewed together. If the boundary cannot be established, leave the feature unavailable.
- The daemon instance UUID distinguishes reused generation numbers. It provides no authorization.
- Cleanup failure can outlive the work deadline. Preserve explicit outstanding resource kinds and verify the serving listener independently.

## Migration Plan

Apply the base menu capability before merging MB-005 into it. Integrate the shared coordinator and report before enabling the action. Older peers keep ordinary menu operations. Rolling back the integration must disable both the action and the private transfer.
