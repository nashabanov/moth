# Design

## Context

The binary calls `moth_tui::run(launch: fn() -> ipc::Result<()>) -> io::Result<()>` asynchronously. The dashboard loads safe catalog labels and IDs, resolves the chosen ID on activation and polls `Request::Observe`. A screen guard restores terminal mode on handled exit.

## Goals / Non-Goals

Use the existing public run entry point and transport, profile and core types from the common starting revision. Keep terminal input, time, catalog and IPC at the existing effect boundaries. The integration agent owns real PTY, daemon and CLI workflows.

## Decisions

Script sequences of key presses and view updates. Test decisions before I/O where direct event handling has no existing test seam. If extraction is needed, keep it private and use the same path in the event loop. Stable ID selection survives reorder and clears on removal. During a pending mutation, repeated keys cannot enqueue another mutation. Quit remains available. After a lost reply the next state comes from observe.

| Input or update | Expected effect |
| --- | --- |
| Open, poll, navigate, quit | Poll reads catalog and observation. Navigation and quit send no command. |
| Enter on a valid selection | Up from disconnected, failed or verified absent daemon. Switch from connected. Busy or incompatible state prevents submission. |
| d with a current snapshot | Submit down once while an action is admitted. |
| New check pending | Preserve the previous timestamped result and local readiness. Show progress and the available traffic sample. |

Use Ratatui TestBackend and explicit timestamps. Verify displayed decisions and evidence with targeted assertions that tolerate wrapping and clock skew.

## Risks / Trade-offs

A simulated key sequence cannot confirm operating-system terminal restoration. Supply the integration agent with quit, interrupt, unavailable-daemon and concurrent-client cases for the existing PTY fixture. Cross-crate mismatches go to the owning agent with the observed input and outcome.
