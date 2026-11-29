# Mixed share links

## ADDED Requirements

### Requirement: Common share-link matrix

Refresh SHALL accept the same supported VLESS and Trojan inputs as standalone import in either subscription encoding and publish a complete revision only after validation.

#### Scenario: Reordered mixed subscription

- **WHEN** a Base64 revision contains the same VLESS and Trojan entries as the previous plain revision in reverse order
- **THEN** each member retains its ID and connection settings.

#### Scenario: Invalid Trojan member

- **WHEN** a recognized Trojan entry is malformed after a valid VLESS entry
- **THEN** refresh rejects the revision, retains prior members and omits both links from diagnostics.
