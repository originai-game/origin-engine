<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `server` module

Authoritative game server RPC and notices: queries, transactional mutations, external actions and server pushes. Calls return a request number immediately and their answers arrive at the start of a later tick (og.ServerAnswered, og.server.result) so simulation remains deterministic and replayable through og.platform.journal. Game code names methods and payloads, never URLs or credentials.

- **TypeScript**: functions are the namespace `og.server`; components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Core** (what most games use): `og.ServerAnswered`, `ServerResult`, `og.server.query`, `og.server.mutate`, `og.server.result`; 13 more are advanced (`og api show server --all`).
- **Index**: [every module](index.md).

```rust
//! Authoritative game server RPC and notices: queries, transactional mutations, external actions and server pushes. Calls return a request number immediately and their answers arrive at the start of a later tick (og.ServerAnswered, og.server.result) so simulation remains deterministic and replayable through og.platform.journal. Game code names methods and payloads, never URLs or credentials.
#![og::module(
    server,
    core(query, mutate, result, ServerResult, ServerAnswered)
)]
  // declarations follow, each on its own page
```

<sub>Module `server` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`ServerCallKind`](server/type-ServerCallKind.md) | enum |  | Server call kind: read-only query, transactional mutation or external action. |
| [`ServerError`](server/type-ServerError.md) | struct |  | Why a server call failed. |
| [`ServerHostInfo`](server/type-ServerHostInfo.md) | struct |  | Host attachment carried by og_server_set_host as OGWire. |
| [`ServerHostCall`](server/type-ServerHostCall.md) | struct |  | One queued server call carried by og_server_take as OGWire. |
| [`ServerHostError`](server/type-ServerHostError.md) | struct |  | A server host's refusal; omitted retryability follows the error code. |
| [`ServerHostAnswer`](server/type-ServerHostAnswer.md) | struct |  | A server host's answer carried by og_server_answer as OGWire. |
| [`ServerHostNotice`](server/type-ServerHostNotice.md) | struct |  | A server-pushed notice carried by og_server_notify as OGWire. |
| [`og.ServerAnswered`](server/record-ServerAnswered.md) | event |  | A server answer arrived at the start of this tick; read it with og.server.result. |
| [`og.ServerNotice`](server/record-ServerNotice.md) | event |  | A server-pushed notice arrived at the start of this tick; read it with og.server.notice. |
| [`ServerResult`](server/type-ServerResult.md) | struct |  | The answer to one server call. |
| [`ServerNoticeData`](server/type-ServerNoticeData.md) | struct |  | A notice announced by og.ServerNotice. |
| [`ServerInfo`](server/type-ServerInfo.md) | struct |  | Status of the attached game server host. |
| [`og.server.query`](server/fn-query.md) | function | `(world: World, method: string, args?: WireValue): Result<number>` | Call a read-only server query method. |
| [`og.server.mutate`](server/fn-mutate.md) | function | `(world: World, method: string, args?: WireValue): Result<number>` | Call a transactional server mutation method with an automatic idempotency key. |
| [`og.server.action`](server/fn-action.md) | function | `(world: World, method: string, args?: WireValue): Result<number>` | Call an external-IO server action method. |
| [`og.server.result`](server/fn-result.md) | function | `(world: World, request: number): ServerResult \| null` | Read the answer to a server call once it has arrived at a tick boundary. |
| [`og.server.notice`](server/fn-notice.md) | function | `(world: World, notice: number): ServerNoticeData \| null` | Read a server notice announced by og.ServerNotice. |
| [`og.server.info`](server/fn-info.md) | function | `(world: World): ServerInfo` | Status of the game server connection and pending calls. |
