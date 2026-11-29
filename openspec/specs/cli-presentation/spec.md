# cli-presentation Specification

## Purpose

Give scripts and terminal users a small set of named profile commands, predictable output and actionable session diagnostics.

## Requirements

### Requirement: Readable command output

Moth SHALL expose bare moth, edit, up [profile], down, ping [profile], logs [profile], status [--json], help and version. Human output SHALL identify the named target, actual verified endpoint when ready and an actionable sanitized failure. Long waits SHALL report stage changes on stderr. Routine results belong on stdout.

#### Scenario: Interactive status

- **WHEN** cleanup remains outstanding
- **THEN** status describes the failed stage and directs the user to retry down. An observed failed phase is a successful status query.

#### Scenario: Pipeline

- **WHEN** either input or output is redirected or terminal capabilities are unsuitable
- **THEN** bare moth, edit and unnamed up or ping exit 2 with guidance before launching an editor, picker or daemon. Named up and ping, logs, down, status, help and version operate without prompts or terminal control codes. Successful status --json emits exactly one versioned JSON object.

#### Scenario: Narrow terminal

- **WHEN** an explicit connection succeeds at a nondefault HTTP or SOCKS address in a narrow terminal
- **THEN** stdout includes its actual protocol, address and port in plain text.

#### Scenario: Interrupt a client

- **WHEN** Escape cancels an unsubmitted selector or SIGINT interrupts a CLI wait
- **THEN** exit 130, restore the terminal and leave the selection unsubmitted or detach from an accepted lifecycle operation. An interrupted ping requests cancellation of that attempt. On an uncertain reply recommend status or logs before retrying.

#### Scenario: Removed command

- **WHEN** a script supplies any retired public command or option
- **THEN** exit 2 with sanitized usage on stderr and no mutation, including when a rejected argument contains a credential. Operational and transport failures exit 1.
