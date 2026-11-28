<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-SharedOpAnswered"></a>

### `og.SharedOpAnswered` (event)

The server's answer to this client's og.shared.put or og.shared.remove. Refused when the object's version was not the one expected, it lies outside this visitor's sight, or ops came faster than the server's events a second.

Token `og.SharedOpAnswered`, registered under the schema name `og.SharedOpAnswered`; its value type is `SharedOpAnswered`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `op` | `number` | `0` | — | — | — | The op, as og.shared.put or og.shared.remove returned it. |
| `taken` | `boolean` | `false` | — | — | — | Whether the server applied it. |
| `version` | `number` | `0` | — | — | — | The object's version now (0: there is none). |

```rust
/// The server's answer to this client's og.shared.put or og.shared.remove. Refused when the object's version was not the one expected, it lies outside this visitor's sight, or ops came faster than the server's events a second.
#[og::event]
pub struct SharedOpAnswered {
    /// The op, as og.shared.put or og.shared.remove returned it.
    pub op: u32,
    /// Whether the server applied it.
    pub taken: bool,
    /// The object's version now (0: there is none).
    pub version: u32,
}
```

<sub>Module `shared` line 162</sub>
