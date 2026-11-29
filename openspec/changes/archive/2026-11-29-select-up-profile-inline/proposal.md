## Why

Running `moth up` to choose a proxy currently takes over the terminal with a full-screen selector. An inline prompt lets users choose a saved profile while keeping the shell command and preceding output in view.

## What Changes

- Show a compact list of saved profile names beneath the command. Support keyboard navigation, search and explicit confirmation, with distinct markers for the highlighted and active profiles.
- On confirmation, connect or switch through the existing CLI activation path and print the verified endpoint. On cancellation, return to the shell.

## Capabilities

### New Capabilities

### Modified Capabilities

- `cli-presentation` specifies inline profile selection for interactive `moth up` without an argument.

## Impact

CLI dispatch, selection rendering and terminal cleanup, command help, README and pseudo-terminal tests. The change reuses the profile catalog and daemon activation contract.
