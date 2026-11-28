<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="record-PixelTerrain"></a>

### `og.PixelTerrain` (component)

Destructible 2D ground of square cells: ground, bedrock or empty. Its og.Transform's position is cell (0, 0)'s bottom-left corner, x right, y up (rotation and scale unused). Filled the first tick it is seen; carve2d, fill2d, explode2d and fracture2d change it in the tick (og.destruction2d, before og.physics).

Each `chunk` × `chunk` block with a solid cell is an entity with a static native polyline og.Collider of its outline smoothed within `tolerance`, rebuilt only when a change touches it. Ground no longer joined through cell sides to bedrock or the bottom row falls as og.PixelPiece entities.

Also known as: destructible terrain, pixel terrain, worms terrain, noita, carve ground, deformable terrain, 2D destruction

Token `og.PixelTerrain`, registered under the schema name `og.PixelTerrain`; its value type is `PixelTerrain`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `256` | 1 … 4096 | — | — | Its cells across. Changing it starts the terrain over, filled again. |
| `height` | `number` | `128` | 1 … 4096 | — | — | Its cells up. Changing it starts the terrain over, filled again. |
| `cellSize` | `number` | `0.0625` | ≥ 0.001 | `m` | — | A cell's side. |
| `chunk` | `number` | `32` | 4 … 256 | — | — | The side of the blocks of cells that collide and rebuild together: smaller rebuilds less per carve and makes more colliders. Changing it starts the terrain over, filled again. |
| `ground` | `number` | `0.5` | 0 … 1 | `ratio` | — | How much of its height is ground (bedrock included) when it is first filled; 0 starts it empty, to build with fill2d. |
| `bedrock` | `number` | `1` | — | — | — | The rows of bedrock at its bottom when it is first filled: never carved, and what the ground must stay joined to (as to the bottom row) to stand. |
| `seed` | `number` | `0` | — | — | — | The seed of its grain and of the pieces explode2d and fracture2d cut. |
| `color` | `Color` | `{ r: 0.30, g: 0.18, b: 0.09 }` | — | — | — | The ground's colour. |
| `bedrockColor` | `Color` | `{ r: 0.10, g: 0.10, b: 0.11 }` | — | — | — | The bedrock's colour. |
| `grain` | `number` | `0.15` | 0 … 1 | — | — | How much each ground cell's brightness varies, fixed per cell by the seed (pieces keep the grain of the ground they were). |
| `layer` | `number` | `0` | — | — | — | Its sprite's draw order (its pieces' too); higher draws on top. |
| `friction` | `number` | `0.6` | ≥ 0 | — | — | Its colliders' and its pieces' friction. |
| `density` | `number` | `1000` | ≥ 1 | `kgPerM3` | — | Its pieces' density (per square metre in 2D). |
| `layers` | `number` | `1` | — | — | — | Its colliders' and pieces' collision layers, as og.Collider.layers. |
| `mask` | `number` | `4294967295` | — | — | — | The layers they collide with, as og.Collider.mask. |
| `tolerance` | `number` | `0.5` | 0 … 4 | — | — | How far, in cells, the collision outline may cut across the cells' stair steps. |
| `minPiece` | `number` | `4` | — | — | — | An island cut loose with fewer cells vanishes instead of falling as an og.PixelPiece. |
| `maxPieces` | `number` | `64` | 1 … 1024 | — | — | The most og.PixelPiece entities of this terrain at once: past it the oldest despawn. |
| `solid` | `number` | `0` | — | — | read only | Written: its solid cells (ground and bedrock). |

```rust
/// Destructible 2D ground of square cells: ground, bedrock or empty. Its og.Transform's position is cell (0, 0)'s bottom-left corner, x right, y up (rotation and scale unused). Filled the first tick it is seen; carve2d, fill2d, explode2d and fracture2d change it in the tick (og.destruction2d, before og.physics).
/// Each `chunk` × `chunk` block with a solid cell is an entity with a static native polyline og.Collider of its outline smoothed within `tolerance`, rebuilt only when a change touches it. Ground no longer joined through cell sides to bedrock or the bottom row falls as og.PixelPiece entities.
#[og::aliases(
    "destructible terrain, pixel terrain, worms terrain, noita, carve ground, deformable terrain, 2D destruction"
)]
#[og::component]
#[og::split(destruction2d, physics)]
pub struct PixelTerrain {
    /// Its cells across. Changing it starts the terrain over, filled again.
    #[og::default(256)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Its cells up. Changing it starts the terrain over, filled again.
    #[og::default(128)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// A cell's side.
    #[og::default(0.0625)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub cellSize: f32,
    /// The side of the blocks of cells that collide and rebuild together: smaller rebuilds less per carve and makes more colliders. Changing it starts the terrain over, filled again.
    #[og::default(32)]
    #[og::min(4)]
    #[og::max(256)]
    pub chunk: u32,
    /// How much of its height is ground (bedrock included) when it is first filled; 0 starts it empty, to build with fill2d.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub ground: f32,
    /// The rows of bedrock at its bottom when it is first filled: never carved, and what the ground must stay joined to (as to the bottom row) to stand.
    #[og::default(1)]
    pub bedrock: u32,
    /// The seed of its grain and of the pieces explode2d and fracture2d cut.
    pub seed: u32,
    /// The ground's colour.
    #[og::default(0.30, 0.18, 0.09)]
    pub color: Color,
    /// The bedrock's colour.
    #[og::default(0.10, 0.10, 0.11)]
    pub bedrockColor: Color,
    /// How much each ground cell's brightness varies, fixed per cell by the seed (pieces keep the grain of the ground they were).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    pub grain: f32,
    /// Its sprite's draw order (its pieces' too); higher draws on top.
    pub layer: i32,
    /// Its colliders' and its pieces' friction.
    #[og::default(0.6)]
    #[og::min(0)]
    pub friction: f32,
    /// Its pieces' density (per square metre in 2D).
    #[og::default(1000)]
    #[og::min(1)]
    #[og::unit(kgPerM3)]
    pub density: f32,
    /// Its colliders' and pieces' collision layers, as og.Collider.layers.
    #[og::default(1)]
    pub layers: u32,
    /// The layers they collide with, as og.Collider.mask.
    #[og::default(4294967295)]
    pub mask: u32,
    /// How far, in cells, the collision outline may cut across the cells' stair steps.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(4)]
    pub tolerance: f32,
    /// An island cut loose with fewer cells vanishes instead of falling as an og.PixelPiece.
    #[og::default(4)]
    pub minPiece: u32,
    /// The most og.PixelPiece entities of this terrain at once: past it the oldest despawn.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(1024)]
    pub maxPieces: u32,
    /// Written: its solid cells (ground and bedrock).
    #[og::readonly]
    pub solid: u32,
}
```

<sub>Module `destruction` line 398</sub>
