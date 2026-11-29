# og-probe

The command channel and probe over a host-owned world. [`src/lib.rs`](src/lib.rs)
maps commands, input, hooks, assertions and transport. API definitions are
[`commands.rs`](../og-api/api/commands.rs) and [`probe.rs`](../og-api/api/probe.rs).

`Probe::call` is transport-free JSON-RPC 2.0. Native's `ws` feature serves the
loopback `/probe` WebSocket and rejects browser Origin handshakes. Hello
requires the exact engine build identity. Hosts supply capture, UI, reload and
other facts through hooks; calls run between ticks, never on a clock thread.

Commands schedule input and world operations and report facts. Frames without
a usable renderer are unchecked. Publish compiles out tool-only members and
keeps the player surface. The browser's asynchronous Worker bridge and origin
checks are specified in [web export](../../docs/web-export.md#the-og-probe-wire).

`ui` and `ui_act` read and drive the UI semantically, without frames or
coordinates (`src/probe/semantic.rs`): the accessibility tree by role, name,
value and state, and verbs on a node named by selector (`role/name`, `#id`,
`@ref`, scoped with ` > `), injected as recorded and replayed input. Their
contract is the probe IDL's `UiActRequest` and `UiNode` (`og api show`).
