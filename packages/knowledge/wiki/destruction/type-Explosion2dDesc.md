<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="type-Explosion2dDesc"></a>

### `Explosion2dDesc` (desc struct)

A blast for og.destruction.explode2d.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Its centre, in world space (its xy). |
| `radius` | `number` | `1.5` | ≥ 0 | `m` | — | The hole it blows in every og.PixelTerrain in reach. |
| `debris` | `number` | `0.4` | ≥ 0 | `m` | — | The width of the ring of ground round the hole that it breaks into pieces and throws (0 none): the ground there is cut into Voronoi pieces of about pieceCells cells, each an og.PixelPiece. |
| `pieceCells` | `number` | `24` | ≥ 4 | — | — | About how many cells each thrown piece has. |
| `speed` | `number` | `8` | ≥ 0 | `mps` | — | How fast it throws the pieces it cuts and the islands it cuts loose outwards, at its centre, falling linearly to nothing at radius plus debris; the og.PixelPiece entities already in reach take the same push on their og.Velocity. |

```rust
/// A blast for og.destruction.explode2d.
#[og::desc]
pub struct Explosion2dDesc {
    /// Its centre, in world space (its xy).
    #[og::unit(m)]
    pub point: Vector3,
    /// The hole it blows in every og.PixelTerrain in reach.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// The width of the ring of ground round the hole that it breaks into pieces and throws (0 none): the ground there is cut into Voronoi pieces of about pieceCells cells, each an og.PixelPiece.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub debris: f32,
    /// About how many cells each thrown piece has.
    #[og::default(24)]
    #[og::min(4)]
    pub pieceCells: u32,
    /// How fast it throws the pieces it cuts and the islands it cuts loose outwards, at its centre, falling linearly to nothing at radius plus debris; the og.PixelPiece entities already in reach take the same push on their og.Velocity.
    #[og::default(8)]
    #[og::min(0)]
    #[og::unit(mps)]
    pub speed: f32,
}
```

<sub>Module `destruction` line 550</sub>
