# Companion boundaries

## Context

The user daemon owns accepted lifecycle operations after a client exits. The profile catalog can change independently of a running generation. The current TUI opens with bare `moth`. The existing verification contract uses the owned listener when the tested revision is ready and isolates checks of inactive revisions. These contracts shape what the menu can safely present and invoke.

## Goals / Non-Goals

Keep routine interaction to a native status item and menu with direct actions and no decorative elements. Profile creation, editing and deletion, subscriptions, Xray configuration, routing, detailed logs, interactive report analysis, measurement history and charts belong outside the companion. A full desktop GUI, embedded terminal, independent proxy runtime and independent probe scheduler are out of scope.

## Decisions

- Derive presentation from shared snapshots. Match active rows and observations by captured identity and revision. Show the observation time or age so a historical measurement remains recognizable without choosing a new freshness threshold.
- Leave accepted work and resource cleanup with the daemon. Starting, refreshing or quitting the menu is a client operation. Keep clocks, control reads and terminal launching outside the presentation state model.
- Delegate diagnostics for the captured active revision to a shared isolated operation. Ordinary active-profile ping reuses the live listener. The implementation proposal must identify or specify a shared isolated entry point and its terminal report before wiring the action. Keep deadlines, cancellation and partial cleanup with the diagnostic owner.
- Keep macOS presentation dependencies outside the existing core and daemon boundaries in ADR 0005. Terminal handoff must pass profile identity safely even when names contain spaces or shell metacharacters.

## Risks / Trade-offs

- A control failure can leave the proxy's actual condition unknown. Invalidate the connected display on a failed status read and reconstruct it on recovery.
- A catalog refresh can race a click. Revalidate the selected revision and require fresh selection if it changed before submission.
- Opening a menu after logout or installation may expose terminal or executable discovery failures. Report a short actionable reason and leave the shared session intact.

## Open Questions

The implementation proposal will select the native UI technology and the mechanism for opening the user's terminal. It will also decide whether to offer launch at login, how to build and distribute the application, and the signing and notarization approach.
