<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlantFlowersDesc"></a>

### `PlantFlowersDesc` (desc struct)

Blossom/flower configuration on terminal branches.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `share` | `number` | `1` | 0 … 1 | `ratio` | — | Share of branch tips that flower (0..1). |
| `count` | `number` | `0` | ≤ 64 | — | — | Extra flowers along each terminal branch. |
| `petals` | `number` | `5` | 3 … 24 | — | — | Petals per flower. |
| `size` | `number` | `0.04` | ≥ 0.001 | `m` | — | Petal length. |
| `width` | `number` | `0.6` | 0.05 … 4 | — | — | Petal width as a share of length. |
| `cup` | `number` | `20` | 0 … 85 | `deg` | — | Petal cup lift angle. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Primary petal colour. |
| `color2` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Secondary petal colour. |
| `centerColor` | `Color` | `{ r: 1, g: 0.7, b: 0.05 }` | — | — | — | Flower centre colour. |

```rust
/// Blossom/flower configuration on terminal branches.
#[og::desc]
pub struct PlantFlowersDesc {
    /// Share of branch tips that flower (0..1).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub share: f32,
    /// Extra flowers along each terminal branch.
    #[og::max(64)]
    pub count: u32,
    /// Petals per flower.
    #[og::default(5)]
    #[og::min(3)]
    #[og::max(24)]
    pub petals: u32,
    /// Petal length.
    #[og::default(0.04)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub size: f32,
    /// Petal width as a share of length.
    #[og::default(0.6)]
    #[og::min(0.05)]
    #[og::max(4)]
    pub width: f32,
    /// Petal cup lift angle.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(85)]
    #[og::unit(deg)]
    pub cup: f32,
    /// Primary petal colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Secondary petal colour.
    #[og::default(1, 1, 1)]
    pub color2: Color,
    /// Flower centre colour.
    #[og::default(1, 0.7, 0.05)]
    pub centerColor: Color,
}
```

<sub>Module `procgen` line 1490</sub>
