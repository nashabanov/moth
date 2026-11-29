# Profile latency measurements

## Purpose

A user can check an active proxy with `check`, but cannot compare the network delay to saved servers before connecting. Expose TCP, ICMP and via-proxy measurements in `moth ping` and as explicit dashboard actions. Show the method, elapsed milliseconds and a timestamp or a short failure.

## ADDED Requirements

### Requirement: Profile latency measurements

Moth SHALL measure TCP connect or ICMP echo latency to a selected saved server on explicit request, and offer an HTTPS measurement through its active proxy.

#### Scenario: Disconnected profile

- **WHEN** the operator selects a saved profile and requests TCP ping in CLI or TUI
- **THEN** show the method, timestamp and elapsed milliseconds on success without starting a session.

#### Scenario: Unavailable echo

- **WHEN** ICMP fails due to permissions or the deadline expires
- **THEN** show the method and sanitized cause, release direct probe resources and leave the generation unchanged.

#### Scenario: Via proxy

- **WHEN** the operator requests via-proxy ping for an inactive profile
- **THEN** explain that this mode needs the selected profile active and send no request through another profile.
