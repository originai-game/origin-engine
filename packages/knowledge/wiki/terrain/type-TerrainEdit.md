<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainEdit"></a>

### `TerrainEdit` (struct)

What an edit changed.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `samples` | `number` | `0` | — | — | — | Height or control-map samples it touched. |
| `minHeight` | `number` | `0` | — | `m` | — | The terrain's lowest point now. |
| `maxHeight` | `number` | `0` | — | `m` | — | Its highest now. |
| `stamp` | `number` | `0` | — | — | — | og.terrain.stamp: the stamp's id, for og.terrain.unstamp (from 1). 0 for every other edit. |

```rust
/// What an edit changed.
pub struct TerrainEdit {
    /// Height or control-map samples it touched.
    pub samples: u32,
    /// The terrain's lowest point now.
    #[og::unit(m)]
    pub minHeight: f32,
    /// Its highest now.
    #[og::unit(m)]
    pub maxHeight: f32,
    /// og.terrain.stamp: the stamp's id, for og.terrain.unstamp (from 1). 0 for every other edit.
    pub stamp: u32,
}
```

<sub>Module `terrain` line 596</sub>
