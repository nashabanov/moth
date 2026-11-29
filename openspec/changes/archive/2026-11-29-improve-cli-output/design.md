# Readable command output

## Context

`src/main.rs` renders status and observations. `src/profile_cli.rs` writes tab-separated lists and bare IDs. Scripts in the README capture the ID on stdout.

## Goals / Non-Goals

Give lifecycle commands a short outcome line, group observation details, and align list columns on terminals. Preserve machine-readable forms and script-visible exit behavior.

## Decisions

Use a renderer in the root client with injected terminal width, color capability and display time. Lead with phase and profile. Follow with local readiness, check age, traffic units and applicable failure or cleanup action. Put the label first in terminal lists and keep IDs copyable. At narrow widths wrap details on following lines. Keep existing redirected list formats and single-ID output.

## Risks / Trade-offs

Color and Unicode width vary. Provide textual labels, honor NO_COLOR and test narrow layouts with wide labels. Sanitize control characters before terminal rendering.

## Example terminal output

```text
Connected · Office
Local proxy     Ready
Last check      Passed · 84 ms · 12 s ago
Process traffic Received 128 KiB · Sent 24 KiB
```

Render each line only when the command has evidence for it. A status reply that contains only a profile ID shows that ID. Preserve the exact ID when a friendly name is available in the profile list.
