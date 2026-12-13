# Connect RPC loopback route (fixed 126a, source-only preparation)

No game, Cargo build, test, or network request was executed for this readout. This is the exact desktop transport/RPC path, not a completed runtime acceptance.

## Minimal redirect endpoint

The original `NetClient.java:393-399` accepts the high-priority server `connect(String ip, int port)` call, disconnects quietly, resets Logic, and calls Join.connect. The fixed Rust recipient is `crates/desktop/src/native_network.rs:2568`; schema is `crates/mindustry/src/net/rpc_schema.rs:999`.

- Generated RPC packet ID: **33 / 0x21** (`RpcId::Connect`). Priority **2 / high**, reliable TCP, server-to-client.
- Arguments: nullable TypeIO string (one byte `1`, then Java modified-UTF unsigned-u16 byte count and data), followed by signed **i32 big-endian** port. ASCII `127.0.0.1` is ordinary UTF-8 and modified UTF identically, length9. There is no Player field.
- Packet body: `u8(33) + u16be(argumentBytes.length) + u8(0) + arguments`. Zero means uncompressed. These16 argument bytes are below the codec's36-byte compression threshold.
- TCP envelope: `u16be(packetBody.length) + packetBody`. All integers above are big endian.
- Example target port6569: `00 14 21 00 10 00 01 00 09 31 32 37 2e 30 2e 30 2e 31 00 00 19 a9`.
- Python construction (not executed here):

```python
args = b'\x01' + struct.pack('>H', 9) + b'127.0.0.1' + struct.pack('>i', target_port)
body = bytes([33]) + struct.pack('>H', len(args)) + b'\x00' + args
tcp.sendall(struct.pack('>H', len(body)) + body)
```

## Actual Arc registration before sending the RPC

Bind endpoint A TCP and UDP to the same chosen localhost port. Bind endpoint B independently before redirect, to observe the real second connection attempt.

1. Client connects to A by the ordinary Join UI. Enter a nonempty player name: Join.connect_to returns no Connect command if its name is blank.
2. A accepts TCP and sends `00 06 fe 04 <connection-id:i32be>` (Framework RegisterTCP).
3. Client sends UDP datagram `fe 03 <same connection-id:i32be>` to A. Record its sender and ID.
4. A confirms over TCP with `00 06 fe 03 00 00 00 00` (Framework RegisterUDP; real provider uses zero here).
5. Client transport now emits Connected and the application sends its ordinary ConnectPacket, packet ID3. Read complete TCP envelopes until packet body byte0 is3; no need to interpret its potentially compressed fields solely to identify this event.
6. A sends the RPC33 envelope above and keeps the socket until client closes it. Send no world stream and do not fake `client_loaded`.
7. B records actual new TCP accept and registration handshake. Receiving B's own ordinary client ConnectPacket is stronger confirmation than a SYN/accept alone.
8. End the isolated desktop run normally and close both endpoint sockets. If the run lasts more than12seconds with a live connection, maintain ordinary Framework KeepAlive (`00 02 fe 02` TCP) and respond to Framework Ping request `fe 00 <id:i32> 00` with same ID and final byte1.

This pre-world redirect is valid: `net/net.rs` delivers high-priority RPCs while `client_loaded=false` (around608), unlike ordinary-priority queued packets. `transport.rs:979-1005` requires the two framework registration steps first. A raw protocol endpoint must be described as an actual-socket protocol harness, not as a full hosted game or an unmodified official server. The same redirect RPC can instead be inserted by a local forwarding proxy connected to a real server; its wire format does not change.

## Which repaired boundary this observes

`receive_client_rpc` creates JoinCommand through `ui.join.connect_to`. In126a `with_network_client` (`native_network.rs:1374-1433`) drains its typed local ClientUiAction vector after the split mutable context borrow has ended and invokes `join_command`. `ui_actions.rs` uses `begin_native_connect`, whose `native_network.rs:966-975` scheduling is two ticks (=33ms by run_task_delay), then the real Arc provider connects. No user click on B is needed. Record A's close, B's TCP/UDP handshake and second ConnectPacket, plus the client's actual screen/log. This accepts automatic network Join delivery; it does not accept world transfer, player admission, server gameplay, MenuBuilder cancellation ordering, or full multiplayer compatibility.

## Headless command availability

The current CLI dispatch in `crates/server/src/server_control.rs` has `js` (line371), kick and ordinary administration commands, but the examined server and network call sources contain no dedicated redirect command or outgoing RpcId::Connect helper. Do not assume `js Call.connect(...)` is available: current Console bindings do not establish that API. The exact raw loopback transport route above is therefore a smaller well-defined way to exercise the already-existing incoming Connect RPC without modifying production code.

## Supporting source

- `crates/mindustry/src/net/arc_net_provider.rs:28-58,66-104`: packet header, compression, framework IDs.
- `crates/mindustry/src/net/transport.rs:105-119`: u16 TCP envelope.
- `crates/mindustry/src/net/transport.rs:817-844,867-880`: actual server registration messages.
- `crates/mindustry/src/net/transport.rs:979-1027`: client registration state and UDP registration retry.
- `crates/mindustry/src/io/type_io.rs:761-775`: nullable string encoding.
- `crates/mindustry/src/net/net.rs:26`: ConnectPacket built-in ID3.
- `crates/mindustry/src/net/rpc_schema.rs:118,999-1019,4786`: Connect33, high priority and recipient permission.
- `crates/desktop/src/native_network.rs:2568`: quiet disconnect/reset/Join output.
