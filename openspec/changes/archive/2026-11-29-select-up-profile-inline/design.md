## Context

The root command calls choose for both up and ping. For an unnamed target, choose enters moth-tui's terminal loop, whose Screen guard switches stdout to the alternate screen. The CLI already accepts the selected Input and owns the ensuing activation, progress reporting and signal handling.

## Goals / Non-Goals

Change the presentation of unnamed up. Bare moth keeps its dashboard, unnamed ping keeps its verification selector, and explicit profile names follow the existing direct path.

## Decisions

- Route unnamed up to a dedicated inline prompt. Reuse the existing pure Selection model for filtering, navigation and revision identity. Keep only a bounded window of matching names visible so large catalogs remain navigable. Display arrows, search and confirm/cancel hints. In search mode Enter finishes the filter; Enter in selection mode confirms the highlighted row.
- Render the prompt on terminal stderr and read keyboard events from terminal input. Apply the existing interactive capability checks and check that stderr can display a prompt before changing terminal state. If unsuitable, exit 2 with named-command guidance. Redraw only the lines occupied by the prompt. One guard owns temporary terminal modes and restores them on confirmation, cancellation, signals and I/O errors before the activation wait begins.
- Read active identity from an existing daemon through a read-only observation. Populate names from the catalog even if no daemon is running. Mark an active revision only when verified. Load a fresh catalog snapshot on confirmation and resolve the name and ProfileRef from that same snapshot. On mismatch require reselection. Pass the resulting pinned Input to the existing lifecycle call.
- A dashboard embedded in a smaller viewport would still couple this prompt to dashboard actions and polling. Reusing the selection logic alone keeps terminal ownership and the activation boundary explicit.

## Risks / Trade-offs

Terminal wrapping and resizing can make a redraw erase earlier shell output. Bound prompt width by display cells and test resizing with long names in a pseudo-terminal. A catalog edit can reorder rows while the prompt is open. Compare profile identity and revision on confirmation so an old row index cannot select its replacement.
