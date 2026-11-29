<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostInfo"></a>

### `RoomHostInfo` (struct)

What carries rooms here, and the room named by a Play link.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `host` | `string` | `""` | — | — | — | Provider name, or `none`. |
| `join` | `string` | `""` | — | — | — | Room to join once; empty without a Play link. |

```rust
/// What carries rooms here, and the room named by a Play link.
pub struct RoomHostInfo {
    /// Provider name, or `none`.
    pub host: String,
    /// Room to join once; empty without a Play link.
    pub join: String,
}
```

<sub>Module `hosttransport` line 4</sub>
