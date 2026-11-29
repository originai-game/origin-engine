<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoomNode"></a>

### `RoomNode` (struct)

One room of the graph.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `prefabs` | `readonly number[]` | `[]` | — | — | — | The prefabs it may take, by index (empty: any). |

```rust
/// One room of the graph.
pub struct RoomNode {
    /// The prefabs it may take, by index (empty: any).
    pub prefabs: List<u32>,
}
```

<sub>Module `procgen` line 624</sub>
