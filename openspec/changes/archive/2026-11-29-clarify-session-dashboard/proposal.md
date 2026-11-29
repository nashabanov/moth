# Session activity and identity

## Why

The dashboard shows process observations, but a user needs to see at a glance whether the current session is enabled, carrying traffic or reporting an error.

## What Changes

- Show a color-and-text session status, outbound protocol, transport, security, input origin, local inbound and sanitized errors. Keep the active session visible when the highlighted profile changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-dashboard` — Session activity and identity

## Impact

macOS nettop supplies process socket counts at roughly one-second intervals, including loopback and overhead. Use the daemon generation and captured input for identity. A selected row or a profile name cannot establish protocol.
