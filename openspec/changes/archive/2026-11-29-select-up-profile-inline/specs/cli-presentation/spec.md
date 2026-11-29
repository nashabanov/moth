## ADDED Requirements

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
