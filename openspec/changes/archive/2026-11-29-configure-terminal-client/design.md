# Terminal client TOML preferences

## Context

The private catalog is already TOML and `up --config` accepts Xray JSON. Keep client settings in a separate `settings.toml` beside the user catalog. Parse settings in the root binary and pass typed display and action values into the dashboard.

## Goals / Non-Goals

Load a user TOML file for session fields, keyboard bindings and a default launch URI. Support an explicit settings path and retain explicit CLI input precedence.

## Decisions

Offer global `--settings PATH`. A missing default file uses built-ins. An explicitly missing or malformed file fails before action. Resolve `up --profile`, `up --config` or explicit picker before the configured link. Bare `up` resolves the link into an ephemeral validated input. Reading settings alone never imports or connects. Resolve keys by action, reject duplicate effective chords and keep Ctrl-C available. Load once per invocation.

Example user settings (synthetic credential):

```toml
[connection]
link = "vless://01234567-89ab-4def-8123-456789abcdef@example.invalid:443?type=tcp&security=tls"

[session]
fields = ["protocol", "traffic"]

[keys]
stop = "s"
```

Offer protocol, source, transport, security, inbound, traffic and last-check fields as optional groups. Use the same action registry for navigation, activation, stop, exit and any installed ping or removal actions.

## Risks / Trade-offs

Parser errors can reveal an entire TOML line. Emit only a safe field name or line number. Require an owner-only regular file for a credential-bearing link. Preserve a visible status and error summary even when optional fields are hidden.
