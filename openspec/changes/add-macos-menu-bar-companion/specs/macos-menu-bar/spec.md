# macOS Menu Bar Companion

## Purpose

Give macOS users access to shared Moth session state and everyday connection controls from the system menu bar.

## ADDED Requirements

### Requirement: MB-001 Native status indicator

The companion SHALL use a minimal monochrome Moth icon with visually distinguishable Disconnected, Connecting, Connected, Disconnecting, Error and Runtime unavailable states. It SHALL follow native menu bar conventions in light and dark appearances.

#### Scenario: Observe without opening the menu

- **WHEN** the runtime enters any of the six display states in either system appearance
- **THEN** the status item identifies that state with the menu closed, and ordinary operation creates neither a main window nor a Dock icon.

### Requirement: MB-002 Connection overview

The menu header SHALL show Moth, the current connection status, the captured active profile name when present and its latest available latency with observation time or age.

#### Scenario: Missing or historical measurement

- **WHEN** the menu opens for a revision with no latency measurement
- **THEN** the header omits latency. When a prior measurement exists for that revision, its original age or time remains visible across refreshes.

### Requirement: MB-003 Profile list

The companion SHALL list every saved profile by name, mark the active revision and show its last known latency per row when available, with the same freshness rules as the header.

#### Scenario: Catalog changes while connected

- **WHEN** another client adds a profile and edits or removes the running profile's saved entry
- **THEN** the list updates automatically, the header retains the running session's captured name, and a replacement revision inherits neither its active marker nor its measurement.

### Requirement: MB-004 Profile selection

Selecting a saved revision SHALL request activation through shared connection control if disconnected, switch if another revision is active and preserve an identical ready session.

#### Scenario: Connect, switch and select again

- **WHEN** a user selects A while disconnected, then selects B after A connects, then selects B again after B connects
- **THEN** independent status reads show A followed by B, and the final selection preserves B's generation without reconnecting.

### Requirement: MB-005 Run diagnostics

Run Diagnostics SHALL be available for a confirmed active profile, request an isolated diagnostic session for its captured revision through the shared diagnostic subsystem and open the detailed result in the user's terminal. The action SHALL be disabled without an active profile.

#### Scenario: Diagnose a live connection

- **WHEN** the user invokes diagnostics while the active proxy is serving traffic
- **THEN** the isolated attempt produces its own terminal result, including any failure, while the original generation and listener continue serving.

### Requirement: MB-006 Open in terminal

Open in Terminal SHALL launch the interactive Moth TUI in the user's terminal.

#### Scenario: Open TUI while connected

- **WHEN** the user selects Open in Terminal
- **THEN** the external terminal displays the interactive TUI for the existing session and the companion creates no terminal emulator.

### Requirement: MB-007 Disconnect

Disconnect SHALL submit the shared disconnect action for an active connection and SHALL be disabled when disconnected.

#### Scenario: Disconnect a ready session

- **WHEN** the user selects Disconnect and the daemon confirms cleanup
- **THEN** the menu reports Disconnected, clears the active marker and disables Disconnect.

### Requirement: MB-008 Shared control and observations

The companion SHALL use the same profile catalog, connection state, lifecycle operations, reachability results and diagnostic subsystem as CLI and TUI. It SHALL own neither a proxy runtime nor a network-check scheduler.

#### Scenario: Passive observation

- **WHEN** the user opens or refreshes the menu after another client has measured a profile
- **THEN** the menu shows the shared result for that revision without starting an engine or issuing another probe.

### Requirement: MB-009 Cross-client synchronization

Changes made through any client SHALL become visible to the other clients on their next state refresh without restarting them.

#### Scenario: Act from both interfaces

- **WHEN** the CLI activates A, the TUI switches to B and the user then disconnects B from the companion
- **THEN** the running companion reflects both activations in order when observed after each completes, and both terminal clients observe the disconnection.

### Requirement: MB-010 Independent client lifecycle

Quitting the companion SHALL leave the daemon and active proxy running. Relaunch SHALL read the current authoritative state.

#### Scenario: Change session while the companion is closed

- **WHEN** the user quits the companion while A is active, confirms A still serves traffic, switches to B from the CLI and relaunches the companion
- **THEN** the menu shows B without starting or replacing a session.

### Requirement: MB-011 Error handling

The companion SHALL reflect the actual session state and distinguish a reported connection error from unavailable control. It SHALL show a concise sanitized reason and direct detailed investigation to the CLI or diagnostics.

#### Scenario: Control becomes unreachable

- **WHEN** the last snapshot was Connected and the next status read cannot reach the runtime
- **THEN** the icon and menu show Runtime unavailable, clear any claim of an active connection and restore the actual state after a successful read.

#### Scenario: Switch fails

- **WHEN** the runtime reports that a switch failed
- **THEN** the menu explains the failure briefly and shows the surviving active profile if confirmed, or Error if the runtime reports a failed session.
