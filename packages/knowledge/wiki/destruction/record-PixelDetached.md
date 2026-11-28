<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="record-PixelDetached"></a>

### `og.PixelDetached` (event)

Cells of an og.PixelTerrain (or of an og.PixelPiece fracture2d broke) broke loose during the tick, read the tick after: one for each piece, in the order they were cut, for its sound, its dust, its score.

Token `og.PixelDetached`, registered under the schema name `og.PixelDetached`; its value type is `PixelDetached`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `terrain` | `Entity` | `0` | — | — | — | The og.PixelTerrain. |
| `piece` | `Entity` | `0` | — | — | — | The og.PixelPiece it became; 0 for an island under minPiece, which vanished. |
| `cells` | `number` | `0` | — | — | — | Its cells. |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | Its centre. |
| `cause` | `number` | `0` | — | — | — | What broke it loose: CAUSE_CARVE, CAUSE_EXPLOSION or CAUSE_FRACTURE. |

```rust
/// Cells of an og.PixelTerrain (or of an og.PixelPiece fracture2d broke) broke loose during the tick, read the tick after: one for each piece, in the order they were cut, for its sound, its dust, its score.
#[og::event]
#[og::split(destruction2d, physics)]
pub struct PixelDetached {
    /// The og.PixelTerrain.
    pub terrain: Entity,
    /// The og.PixelPiece it became; 0 for an island under minPiece, which vanished.
    pub piece: Entity,
    /// Its cells.
    pub cells: u32,
    /// Its centre.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// What broke it loose: CAUSE_CARVE, CAUSE_EXPLOSION or CAUSE_FRACTURE.
    pub cause: u32,
}
```

<sub>Module `destruction` line 504</sub>
