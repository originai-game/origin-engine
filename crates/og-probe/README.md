# og-probe

The command channel and probe: `Probe::call` is transport-free JSON-RPC 2.0;
the `ws` feature serves the native loopback `/probe` WebSocket. Hello requires
the exact engine build identity. Calls run between ticks. `ui` and `ui_act`
([`src/probe/semantic.rs`](src/probe/semantic.rs)) drive the UI by
accessibility tree. Members are in [`commands.rs`](../og-api/api/commands.rs)
and [`probe.rs`](../og-api/api/probe.rs); the browser side is in
[web export](../../docs/web-export.md#the-og-probe-wire).
