# Experiment design

## Context

The current config reader accepts a single loopback SOCKS5 or HTTP inbound. The startup probe attributes a TCP listener to the owned child. A tunnel requires independent evidence of interface ownership and packet delivery.

## Goals / Non-Goals

Determine feasibility for a named macOS build, architecture and Xray binary. Defer production helper installation, default-route capture and DNS integration.

## Decisions

Start with the tagged source, build constraints and exact binary identity. Separate tunnel creation, interface configuration, route installation, packet transfer and teardown in the permission matrix. For each operation record the caller, required authority, official API reference and observed outcome under an ordinary user. Distinguish executable permissions, user authorization and signing entitlements.

Use a disposable VM or isolated test Mac with an independent control channel. Keep the destination on a test subnet and install only the fixture host route if required. Record interface, routes and resolver state before acquisition. Send a uniquely identifiable payload and verify it at the controlled peer. Exercise normal stop, denied authorization and interruption after partial acquisition. Record the owner and release result for each resource.

If a privileged operation is necessary and the tagged build supports the packet path, prototype only that operation behind an authenticated local test boundary. Demonstrate rejection of an unauthorized caller and parameters outside the fixture scope. Keep the session daemon unprivileged.

## Risks / Trade-offs

A tunnel device appearing is insufficient evidence of packet transfer. A successful elevated run alone leaves the minimum authority unknown. Record verified combinations, unsupported combinations and unresolved questions separately. Recommend production design only for combinations with transfer, privilege separation and restoration evidence.

## Disposition

Source tracing, binary identification and config validation are complete. Runtime authority, packet transfer and restoration remain unverified. The original plan above records the study design. The remaining isolated trials moved to future acceptance. [Deferred macOS acceptance](../../../specs/macos-platform-acceptance/spec.md)
