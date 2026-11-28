<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavRebuild"></a>

### `NavRebuild` (struct)

What an obstacle change rebuilt.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tiles` | `readonly number[]` | `[]` | — | — | — | The tiles rebuilt, by index. |
| `polygons` | `number` | `0` | — | — | — | The navmesh's polygons now. |

```rust
/// What an obstacle change rebuilt.
pub struct NavRebuild {
    /// The tiles rebuilt, by index.
    pub tiles: List<u32>,
    /// The navmesh's polygons now.
    pub polygons: u32,
}
```

<sub>Module `nav` line 564</sub>
