# Profiles

Run `moth edit` in a terminal. Moth opens a private TOML draft using `VISUAL`, then `EDITOR`, with `vi` as the fallback. Use one source field (`url` or `file`) per named table. The optional `tunnel_dns` field selects an IPv4 or IPv6 resolver for the macOS tunnel and defaults to Cloudflare’s `1.1.1.1`. File references are relative to the Moth profile directory or absolute, and require owner-only regular JSON files.

```toml
[profiles.office]
url = "trojan://synthetic@proxy.example.invalid:443"

[profiles.home]
file = "home.json"
```

Save and close the editor to validate the entire document. Invalid changes can be corrected in the same editor transaction. Reopening after another writer saved starts from the latest publication. `moth up office` connects or switches through the daemon and prints the verified endpoint. In a terminal, run `moth up` to choose beneath the command. Use ↑/↓ to move or `/` to filter by name. Enter applies the filter, then Enter on the highlighted row confirms it. The `>` marks your selection and `[active]` marks the connected revision. Esc or Ctrl-C cancels. Use `moth up PROFILE` in scripts or with redirected streams. Editing a table or deleting it leaves the running session intact. To reconnect after changing a profile, run `moth up NAME` explicitly.

On first edit with a legacy catalog, review the generated static JSON references before saving. Source URLs stay in the old catalog. A previously configured default link can be copied into a named table manually. The default data directory is `~/Library/Application Support/Moth`. It holds plaintext credentials in owner-only files. Keep the original catalog and settings for rollback. An ungraceful editor or client termination can leave a private draft or staged JSON directory there. Inspect it before removing anything. The accepted configuration may still reference imported JSON files. To return to the previous binary, disconnect explicitly, shut down the daemon, then use the preserved catalog. Subsequent named-profile edits live in the separate private snapshot.

## Configuration

Use one explicit unauthenticated loopback TCP inbound (SOCKS5 or HTTP) and one outbound. For VLESS and Trojan, supported transports include raw TCP, WebSocket, HTTPUpgrade, gRPC, XHTTP and mKCP. The share-link compatibility table below lists the validated combinations. Import a regular JSON file up to 1 MiB. It supports flat server settings and the single-server Xray forms `vnext/users` and `servers`. The supported stream settings include inline TLS or REALITY client parameters. The schema rejects unknown fields, external file references, custom routing, UDP on the local listener and additional listeners.

This synthetic Trojan configuration exercises local readiness. Replace the outbound values with your server configuration for actual use.

```json
{
  "inbounds": [
    {"protocol": "socks", "listen": "127.0.0.1", "port": 1080, "settings": {"auth": "noauth"}}
  ],
  "outbounds": [
    {
      "protocol": "trojan",
      "settings": {"address": "example.invalid", "port": 443, "password": "synthetic"},
      "streamSettings": {"network": "raw", "security": "tls", "tlsSettings": {"serverName": "example.invalid"}}
    }
  ]
}
```

For VLESS, use protocol `vless` with server settings such as `{"address":"example.invalid","port":443,"id":"f39b56aa-a622-4a84-8ef0-05d857928227","encryption":"none"}`. Validation and launch use the same private copy of the original bytes and the input file's parent directory. Moth removes the copy during shutdown.

## Share-link compatibility

Moth accepts the following combinations on Xray 26.11.9. Trojan defaults to raw TCP and TLS. VLESS requires an explicit security value. To use plaintext, specify `security=none` explicitly. Plaintext exposes Trojan authentication material to observers on the path. [Field mappings, synthetic examples and verification evidence](https://github.com/nashabanov/moth/blob/main/docs/share-link-matrix.md)

| Transport | Security for VLESS and Trojan | Share-link options |
| --- | --- | --- |
| `raw`, `tcp` (default) | TLS, REALITY, none | Optional HTTP header with host and path lists. VLESS Vision and Vision `-udp443` require TLS or REALITY. |
| `ws`, `websocket` | TLS, none | Host, path, optional early-data length and the standard WebSocket subprotocol header. |
| `httpupgrade` | TLS, none | Host and path. |
| `grpc`, `gun` | TLS, REALITY, none | Optional service name (empty by default), optional authority, gun (default) or multi mode. |
| `xhttp`, `splithttp` | TLS, REALITY, none | Host, path, auto (default), packet-up, stream-up or stream-one. Inline options include headers, padding, upload limits, multiplexing and split download settings. |
| `kcp`, `mkcp` | TLS, none | UDP transport to the peer, optional MTU and interval. The local listener serves TCP. |

VLESS accepts UUIDs, custom IDs and client encryption strings. Trojan passwords are percent-decoded once. TLS options include SNI, fingerprints, ALPN, SHA-256 pins, certificate names and inline ECH. REALITY supports public keys, short IDs, spider paths and optional ML-DSA verification. The fixture exercises paired inline FinalMask settings. Unsupported settings and conflicting aliases reject the edit and preserve the last accepted revision.

Update the CLI and daemon together before using mKCP. Session identity in `moth status --json` reports `transport: "kcp"` for mKCP. Older clients with a closed transport enum cannot decode that value.
