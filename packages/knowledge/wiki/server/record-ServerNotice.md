<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="record-ServerNotice"></a>

### `og.ServerNotice` (event)

A server-pushed notice arrived at the start of this tick; read it with og.server.notice.

Token `og.ServerNotice`, registered under the schema name `og.ServerNotice`; its value type is `ServerNotice`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `notice` | `number` | `0` | — | — | — | The notice's sequence number, for og.server.notice. |

```rust
/// A server-pushed notice arrived at the start of this tick; read it with og.server.notice.
#[og::event]
pub struct ServerNotice {
    /// The notice's sequence number, for og.server.notice.
    pub notice: u32,
}
```

<sub>Module `server` line 103</sub>
