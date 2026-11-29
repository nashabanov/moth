# macOS system VPN

## Purpose

Let a Mac user connect a saved Moth profile from System Settings and route Internet traffic from applications that have no proxy configuration.

## ADDED Requirements

### Requirement: Enroll a native VPN configuration
Moth SHALL register one identifiable VPN configuration for the selected supported profile with user approval. Registration SHALL be repeatable and keep credentials out of visible preferences and diagnostics.

#### Scenario: Approve or deny enrollment
- **WHEN** the user approves setup twice for the same profile
- **THEN** System Settings lists one Moth VPN and existing VPN configurations retain their settings.
- **WHEN** the user denies initial setup
- **THEN** setup reports the denial and leaves no active tunnel or newly installed Moth configuration.

### Requirement: Connect from System Settings
The user SHALL be able to start and stop the enrolled VPN from System Settings with the setup application and CLI closed. Connected status SHALL require a usable forwarding engine and installed tunnel and resolver settings.

#### Scenario: Start the enrolled profile
- **WHEN** the user activates Moth in System Settings
- **THEN** the enrolled profile starts and System Settings shows the connection outcome within a bounded startup deadline.
- **WHEN** that profile is unavailable or cannot carry the required traffic
- **THEN** startup fails with a sanitized reason and releases partial acquisitions.

### Requirement: Route Internet traffic through the selected profile
While connected, Moth SHALL direct Internet-bound application traffic and system DNS through the tunnel across IPv4 and IPv6. It SHALL forward TCP and UDP and drop unsupported payloads without direct fallback. Any necessary underlay traffic SHALL be limited to establishing and maintaining the tunnel and documented platform exceptions.

#### Scenario: Applications use ordinary sockets
- **WHEN** clients without proxy settings send TCP and UDP over both address families and request an uncached name with the system resolver
- **THEN** controlled destinations observe the selected outbound's egress and the controlled resolver receives the query through that outbound. A capture on the physical network shows no direct client packets or test DNS query.

#### Scenario: Forwarding fails while active
- **WHEN** the engine exits or the underlay changes and forwarding becomes unusable
- **THEN** Moth invalidates readiness and either recovers within a bounded deadline or reports disconnection. Application probes cannot leave directly while the VPN reports connected.

### Requirement: Release owned network state
Disconnect and removal SHALL release the session's owned resources within a cleanup deadline, preserve other owners' settings and expose any incomplete cleanup for retry.

#### Scenario: Stop during startup or after connection
- **WHEN** the user disconnects during activation or an established session
- **THEN** a late callback cannot revive the session, the Moth tunnel and scoped DNS settings are released, ordinary connectivity resumes and the enrolled configuration can be started again.

#### Scenario: Remove enrollment
- **WHEN** the user removes the Moth configuration
- **THEN** any active Moth VPN drains and its entry disappears. Other VPN configurations and newer route or DNS changes remain intact.
