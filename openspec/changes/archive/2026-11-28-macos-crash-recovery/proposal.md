# Investigate recovery after daemon and engine crashes

## Why

The daemon owns the engine, helper processes, socket and private snapshot while it is alive. After an abrupt exit its in-memory ownership ledger disappears. What evidence can a fresh daemon use to distinguish its predecessor's resources from unrelated resources?

## What Changes

Exercise abrupt child and daemon exit across startup, connected operation, switch and cleanup. Inventory residual state, test identity collisions and record which resources a future recovery design could safely reclaim.

## Capabilities

This research change produces experimental evidence. Product behavior and published capability requirements are unchanged.

## Impact

Use a disposable user environment and fixture-owned processes and files. Findings inform a separate recovery proposal. Existing endpoint checks and session startup behavior remain the baseline.
