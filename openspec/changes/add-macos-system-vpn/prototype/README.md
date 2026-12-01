# Darwin descriptor handoff fixture

The prototype isolates one part of task 1.2. A privileged network agent and an ordinary-user packet process follow the role split used by [OpenVPN 3 on macOS](https://github.com/OpenVPN/openvpn3/blob/master/client/ovpncli.cpp). The fixture uses a Moth-specific protocol. Its caller supplies a connected Unix stream, the enrolled UID and an already acquired descriptor. The client sends the single byte `F` and half-closes its stream. The agent checks the kernel peer identity and sends one descriptor with a one-byte acknowledgement.

The caller must serialize admission, close each peer after the exchange, and track the original descriptor through teardown. This primitive does not enforce generation ownership or revoke a descriptor already received by the client.

Run the standalone Darwin test as an ordinary user. It substitutes a pipe for the tunnel. After receipt it spawns a sibling witness with close-by-default inheritance, then maps the received descriptor to FD 3 only for a synthetic packet process. Each child checks its effective UID and descriptor visibility after exec. The packet process reads the fixture byte. The parent checks retention of the sender's descriptor, denial for a mismatched enrollment, and rejection of empty, unknown and extended requests. These checks exercise the fixture launcher. Production launcher integration is task 0.4.

```sh
cd openspec/changes/add-macos-system-vpn/prototype
fixture_dir=$(mktemp -d)
cc -std=c11 -D_DARWIN_C_SOURCE -Wall -Wextra -Werror handoff.c handoff_test.c -o "$fixture_dir/handoff-test" && "$fixture_dir/handoff-test"
```

Qualification still requires a listener with separate client identities, an actual utun descriptor, an ordinary-user Xray launch, independent route and echo observations, and interruption and cleanup trials on the recoverable test Mac.

For the first parser contract run from the repository root on macOS, use `cargo test --locked -p moth --bin moth tunnel_cli_tests`. The positive parser contract should fail at the missing tunnel command before implementation. Parsing these argument vectors does not dispatch commands or install a helper.
