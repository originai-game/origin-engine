<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlantLeavesDesc"></a>

### `PlantLeavesDesc` (desc struct)

Leaf foliage configuration on terminal branches.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shape` | `PlantLeafShape` | `"blade"` | — | — | — | Leaf geometry kind. |
| `count` | `number` | `10` | ≤ 256 | — | — | Leaves per terminal branch. |
| `start` | `number` | `0.1` | 0 … 1 | `ratio` | — | Start fraction along terminal branch (0..1). |
| `end` | `number` | `1` | 0 … 1 | `ratio` | — | End fraction along terminal branch (0..1). |
| `angle` | `number` | `45` | 0 … 175 | `deg` | — | Leaf angle from branch. |
| `facing` | `number` | `0.8` | 0 … 1 | `ratio` | — | How much leaves turn flat towards the sky (0..1). |
| `rows` | `number` | `0` | ≤ 16 | — | — | Leaf phyllotaxis rows around the branch (0: spiral/random, 2: frond). |
| `size` | `number` | `0.4` | ≥ 0.001 | `m` | — | Leaf length. |
| `width` | `number` | `0.5` | 0.05 … 4 | — | — | Leaf width as a share of length. |
| `sizeVariance` | `number` | `0.4` | 0 … 1 | `ratio` | — | Per-leaf random size variation share (0..1). |
| `color` | `Color` | `{ r: 0.09, g: 0.24, b: 0.04 }` | — | — | — | Primary linear leaf colour. |
| `color2` | `Color` | `{ r: 0.17, g: 0.33, b: 0.06 }` | — | — | — | Secondary linear leaf colour. |
| `colorVariation` | `number` | `0.3` | 0 … 1 | `ratio` | — | Per-leaf brightness variation (0..1). |

```rust
/// Leaf foliage configuration on terminal branches.
#[og::desc]
pub struct PlantLeavesDesc {
    /// Leaf geometry kind.
    pub shape: PlantLeafShape,
    /// Leaves per terminal branch.
    #[og::default(10)]
    #[og::max(256)]
    pub count: u32,
    /// Start fraction along terminal branch (0..1).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub start: f32,
    /// End fraction along terminal branch (0..1).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub end: f32,
    /// Leaf angle from branch.
    #[og::default(45)]
    #[og::min(0)]
    #[og::max(175)]
    #[og::unit(deg)]
    pub angle: f32,
    /// How much leaves turn flat towards the sky (0..1).
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub facing: f32,
    /// Leaf phyllotaxis rows around the branch (0: spiral/random, 2: frond).
    #[og::max(16)]
    pub rows: u32,
    /// Leaf length.
    #[og::default(0.4)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub size: f32,
    /// Leaf width as a share of length.
    #[og::default(0.5)]
    #[og::min(0.05)]
    #[og::max(4)]
    pub width: f32,
    /// Per-leaf random size variation share (0..1).
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sizeVariance: f32,
    /// Primary linear leaf colour.
    #[og::default(0.09, 0.24, 0.04)]
    pub color: Color,
    /// Secondary linear leaf colour.
    #[og::default(0.17, 0.33, 0.06)]
    pub color2: Color,
    /// Per-leaf brightness variation (0..1).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub colorVariation: f32,
}
```

<sub>Module `procgen` line 3181</sub>
