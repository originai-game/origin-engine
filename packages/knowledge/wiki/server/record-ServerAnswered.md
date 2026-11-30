<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="record-ServerAnswered"></a>

### `og.ServerAnswered` (event)

A server answer arrived at the start of this tick; read it with og.server.result.

Token `og.ServerAnswered`, registered under the schema name `og.ServerAnswered`; its value type is `ServerAnswered`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `request` | `number` | `0` | — | — | — | The call's request number. |
| `ok` | `boolean` | `false` | — | — | — | Whether the call succeeded. |

```rust
/// A server answer arrived at the start of this tick; read it with og.server.result.
#[og::event]
pub struct ServerAnswered {
    /// The call's request number.
    pub request: u32,
    /// Whether the call succeeded.
    pub ok: bool,
}
```

<sub>Module `server` line 94</sub>
