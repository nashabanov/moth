# cli-presentation Specification

## Purpose

Define command selection, terminal requirements, output streams and exit codes. [User diagnostics](../user-diagnostics/spec.md) defines the information a failure can safely expose.

## Requirements

### Requirement: Readable command output

Moth SHALL expose bare moth, edit, up [profile], down, daemon up, daemon down, ping [profile], logs [profile], status [--json], help and version. The [system tunnel contract](../macos-system-vpn/spec.md) covers `moth tunnel setup`, `up`, `down` and `uninstall`. Human output SHALL identify the named target, actual verified endpoint when ready and an actionable sanitized failure. Long waits SHALL report stage changes on stderr. Routine results belong on stdout.

#### Scenario: Interactive status

- **WHEN** cleanup remains outstanding
- **THEN** status describes the failed stage and directs the user to retry down. An observed failed phase is a successful status query.

#### Scenario: Pipeline

- **WHEN** either input or output is redirected or terminal capabilities are unsuitable
- **THEN** bare moth, edit and unnamed up or ping exit 2 with guidance before launching an editor, picker or daemon. Named up and ping, logs, down, daemon up, daemon down, status, help and version operate without prompts or terminal control codes. Successful status --json emits exactly one versioned JSON object.

#### Scenario: Narrow terminal

- **WHEN** an explicit connection succeeds at a nondefault HTTP or SOCKS address in a narrow terminal
- **THEN** stdout includes its actual protocol, address and port in plain text.

#### Scenario: Interrupt a client

- **WHEN** Escape cancels an unsubmitted selector or SIGINT interrupts a CLI wait
- **THEN** exit 130, restore the terminal and leave the selection unsubmitted or detach from an accepted lifecycle operation. An interrupted ping requests cancellation of that attempt. On an uncertain reply recommend status or logs before retrying.

#### Scenario: Removed command

- **WHEN** a script supplies any retired public command or option
- **THEN** exit 2 with sanitized usage on stderr and no mutation, including when a rejected argument contains a credential. Operational and transport failures exit 1.

#### Scenario: Explicit daemon control

- **WHEN** a script runs `moth daemon up` or `moth daemon down` successfully
- **THEN** it exits 0 and reports the confirmed daemon state on stdout without implying a profile connection.

#### Scenario: Missing or unknown daemon action

- **WHEN** a caller omits the daemon action or supplies an unsupported action
- **THEN** the CLI exits 2 with sanitized usage on stderr and leaves daemon and session state unchanged.

### Requirement: Choose a profile inline for moth up

Interactive `moth up` without a name SHALL present saved profile names beneath the command on the current terminal screen. The prompt SHALL preserve preceding shell output, avoid alternate-screen and full-screen rendering, support arrow-key navigation and name filtering, and distinguish the highlight from the active profile in plain text. Only explicit confirmation of a current saved revision SHALL submit activation.

#### Scenario: Select and connect

- **WHEN** the user filters the list, navigates to a profile and confirms it with Enter
- **THEN** Moth closes the prompt, submits the selected revision once and reports the same progress and verified result as named activation. Prompt and progress belong on stderr and the successful result belongs on stdout.

#### Scenario: Leave without connecting

- **WHEN** the user presses Escape or Ctrl-C before confirmation
- **THEN** Moth restores the terminal, exits 130 and leaves the session untouched.

#### Scenario: Target changes during selection

- **WHEN** the highlighted profile is removed, replaced or revised before confirmation
- **THEN** Moth explains the change, refreshes the list and requires a fresh selection before activation.

#### Scenario: No saved profiles or matches

- **WHEN** the catalog is empty
- **THEN** Moth exits 1 with guidance to add a profile using `moth edit` and submits no activation.
- **WHEN** a filter matches no rows in a populated catalog
- **THEN** the prompt allows the user to edit or clear the filter and Enter submits nothing.

#### Scenario: Scripted invocation

- **WHEN** a profile name is supplied
- **THEN** Moth runs named activation without a prompt.
- **WHEN** the name is omitted and input or output is redirected
- **THEN** Moth exits 2 with guidance to use `moth up PROFILE` before launching a picker or daemon.
