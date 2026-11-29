<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `hosttransport` module

Room and shared-world host transport, carried as OGWire on every engine ABI.

- **TypeScript**: functions are none at module level (its members live on the types below); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! Room and shared-world host transport, carried as OGWire on every engine ABI.
#![og::module(hosttransport)]
  // declarations follow, each on its own page
```

<sub>Module `hosttransport` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`RoomHostInfo`](hosttransport/type-RoomHostInfo.md) | struct |  | What carries rooms here, and the room named by a Play link. |
| [`RoomHostCreate`](hosttransport/type-RoomHostCreate.md) | struct |  | A room's creation request. |
| [`RoomHostJoin`](hosttransport/type-RoomHostJoin.md) | struct |  | A room's join request. |
| [`RoomHostQuick`](hosttransport/type-RoomHostQuick.md) | struct |  | A matchmaking request. |
| [`RoomHostSend`](hosttransport/type-RoomHostSend.md) | struct |  | A message sent through a room provider. |
| [`RoomHostOp`](hosttransport/type-RoomHostOp.md) | union |  | An ordered room operation from the engine to its provider. |
| [`RoomHostPeer`](hosttransport/type-RoomHostPeer.md) | struct |  | A peer named by a room provider. |
| [`RoomHostJoined`](hosttransport/type-RoomHostJoined.md) | struct |  | A successful room join. |
| [`RoomHostPeerJoined`](hosttransport/type-RoomHostPeerJoined.md) | struct |  | Another peer joined, possibly returning after a lost connection. |
| [`RoomHostPeerLeft`](hosttransport/type-RoomHostPeerLeft.md) | struct |  | A peer left the room. |
| [`RoomHostMessage`](hosttransport/type-RoomHostMessage.md) | struct |  | A message received from a room provider. |
| [`RoomHostLeft`](hosttransport/type-RoomHostLeft.md) | struct |  | The room connection ended. |
| [`RoomHostError`](hosttransport/type-RoomHostError.md) | struct |  | A room operation was refused. |
| [`RoomHostEvent`](hosttransport/type-RoomHostEvent.md) | union |  | An ordered room event from its provider to the engine. |
| [`SharedHostConnect`](hosttransport/type-SharedHostConnect.md) | struct |  | Ask the shared-world session provider for a connection. |
| [`SharedHostMessage`](hosttransport/type-SharedHostMessage.md) | struct |  | One binary shared-world protocol message. |
| [`SharedHostOp`](hosttransport/type-SharedHostOp.md) | union |  | An ordered shared-world operation for its host. |
| [`SharedHostInfo`](hosttransport/type-SharedHostInfo.md) | struct |  | What carries shared-world sessions here. |
| [`SharedHostOpen`](hosttransport/type-SharedHostOpen.md) | struct |  | An opened shared-world connection. |
| [`SharedHostClosed`](hosttransport/type-SharedHostClosed.md) | struct |  | A shared-world connection was lost. |
| [`SharedHostRefused`](hosttransport/type-SharedHostRefused.md) | struct |  | A session provider refused a connection. |
| [`SharedHostEvent`](hosttransport/type-SharedHostEvent.md) | union |  | Shared-world host input, applied next tick and journaled without credentials. |
