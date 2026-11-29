<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostLeft"></a>

### `RoomHostLeft` (struct)

The room connection ended.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `reason` | `string` | `""` | — | — | — | Departure reason. |

```rust
/// The room connection ended.
pub struct RoomHostLeft {
    /// Departure reason.
    pub reason: String,
}
```

<sub>Module `hosttransport` line 121</sub>
