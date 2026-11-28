<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="record-PixelPiece"></a>

### `og.PixelPiece` (component)

A piece of an og.PixelTerrain cut loose (an island carve2d cut free, a piece explode2d threw or fracture2d broke off), written by og.destruction2d: a dynamic og.RigidBody with compound convex colliders preserving its cells' concavities and holes, drawn as its cells at its og.Transform (the bottom-left corner of its cell (0, 0), turning with the body). Its cells are world state; despawn it to clear it away.

Token `og.PixelPiece`, registered under the schema name `og.PixelPiece`; its value type is `PixelPiece`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `terrain` | `Entity` | `0` | — | — | read only | The og.PixelTerrain it was part of. |
| `width` | `number` | `0` | — | — | read only | Its cells across. |
| `height` | `number` | `0` | — | — | read only | Its cells up. |
| `cells` | `number` | `0` | — | — | read only | Its solid cells. |
| `tick` | `number` | `0` | — | — | read only | The tick it broke loose. |

```rust
/// A piece of an og.PixelTerrain cut loose (an island carve2d cut free, a piece explode2d threw or fracture2d broke off), written by og.destruction2d: a dynamic og.RigidBody with compound convex colliders preserving its cells' concavities and holes, drawn as its cells at its og.Transform (the bottom-left corner of its cell (0, 0), turning with the body). Its cells are world state; despawn it to clear it away.
#[og::component]
#[og::split(destruction2d, physics)]
pub struct PixelPiece {
    /// The og.PixelTerrain it was part of.
    #[og::readonly]
    pub terrain: Entity,
    /// Its cells across.
    #[og::readonly]
    pub width: u32,
    /// Its cells up.
    #[og::readonly]
    pub height: u32,
    /// Its solid cells.
    #[og::readonly]
    pub cells: u32,
    /// The tick it broke loose.
    #[og::readonly]
    pub tick: u32,
}
```

<sub>Module `destruction` line 483</sub>
