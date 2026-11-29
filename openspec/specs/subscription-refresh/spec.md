# subscription-refresh Specification

## Purpose

Maintain a private catalog of provider-managed server entries that can be refreshed safely while a connection is active.

## Requirements

### Requirement: Explicit subscription refresh
Moth SHALL accept a user-supplied HTTPS subscription URL, assign a source ID and refresh on explicit request. It SHALL accept plain newline-separated VLESS links and their standard Base64 representation, including the 3x-ui raw subscription format. Output SHALL omit subscription URLs, response bodies and credentials.

#### Scenario: Import equivalent representations
- **WHEN** the same supported entries arrive first in a plain list and then in a Base64 list in a different order
- **THEN** both refreshes produce the same members with stable profile IDs and no duplicate entries.

### Requirement: Atomic source reconciliation
Refresh SHALL verify the entire candidate revision before publishing changes for that source. Network, decoding, validation and storage failures SHALL retain the last good revision. Changes to the catalog SHALL leave active session inputs intact.

#### Scenario: Damaged response
- **WHEN** a valid VLESS entry is followed by a malformed VLESS entry, or a fetch times out
- **THEN** the refresh returns a sanitized failure and prior members remain usable.

#### Scenario: Source membership changes
- **WHEN** a valid refresh adds a new entry and omits a previous one
- **THEN** the source's catalog membership changes together, manual profiles remain available and an active removed entry continues running until explicitly stopped or switched.

#### Scenario: Concurrent catalog edits
- **WHEN** a source changes or is removed while its fetch is in flight
- **THEN** the stale result cannot overwrite the newer revision or recreate the removed source.

### Requirement: Common share-link matrix

Refresh SHALL accept the same supported VLESS and Trojan inputs as standalone import in either subscription encoding and publish a complete revision only after validation.

#### Scenario: Reordered mixed subscription

- **WHEN** a Base64 revision contains the same VLESS and Trojan entries as the previous plain revision in reverse order
- **THEN** each member retains its ID and connection settings.

#### Scenario: Invalid Trojan member

- **WHEN** a recognized Trojan entry is malformed after a valid VLESS entry
- **THEN** refresh rejects the revision, retains prior members and omits both links from diagnostics.
