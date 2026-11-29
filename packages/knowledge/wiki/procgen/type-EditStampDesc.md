<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditStampDesc"></a>

### `EditStampDesc` (desc struct)

A heightfield laid on the ground: `columns` × `rows` metres over a `size` rectangle centred on `centre` and turned `rotation` radians about +y, eased in over `falloff` inside its edge.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `centre` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | — | Its centre. |
| `size` | `Vector2` | `{ x: 16, y: 16 }` | — | `m` | — | Its extent along its own x and z. |
| `rotation` | `number` | `0` | — | `rad` | — | Its turn about +y (π/2 takes its +x to the terrain's -z). |
| `columns` | `number` | `2` | 2 … 1025 | — | — | Samples along its x. |
| `rows` | `number` | `2` | 2 … 1025 | — | — | Samples along its z. |
| `heights` | `readonly number[]` | `[]` | — | `m` | — | Its heights in metres, columns × rows, rows from -z, each from -x. |
| `height` | `number \| null` | `null` | — | `m` | — | The height its zero stands at (raise, lower, replace); absent, the mean of the ground under it as it stands. |
| `scale` | `number` | `1` | — | — | — | Multiplies its heights. |
| `blend` | `EditStampBlend` | `"add"` | — | — | — | How it meets the ground. |
| `falloff` | `number` | `0` | ≥ 0 | `m` | — | Metres inside its edge over which it eases in (0: a hard edge). |
| `strength` | `number` | `1` | 0 … 1 | `ratio` | — | How far toward its result (1: all the way). |

```rust
/// A heightfield laid on the ground: `columns` × `rows` metres over a `size` rectangle centred on `centre` and turned `rotation` radians about +y, eased in over `falloff` inside its edge.
#[og::desc]
pub struct EditStampDesc {
    /// Its centre.
    #[og::unit(m)]
    pub centre: Vector2,
    /// Its extent along its own x and z.
    #[og::default(16, 16)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Its turn about +y (π/2 takes its +x to the terrain's -z).
    #[og::unit(rad)]
    pub rotation: f32,
    /// Samples along its x.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(1025)]
    pub columns: u32,
    /// Samples along its z.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(1025)]
    pub rows: u32,
    /// Its heights in metres, columns × rows, rows from -z, each from -x.
    #[og::unit(m)]
    pub heights: List<f32>,
    /// The height its zero stands at (raise, lower, replace); absent, the mean of the ground under it as it stands.
    #[og::unit(m)]
    pub height: Option<f32>,
    /// Multiplies its heights.
    #[og::default(1)]
    pub scale: f32,
    /// How it meets the ground.
    pub blend: EditStampBlend,
    /// Metres inside its edge over which it eases in (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// How far toward its result (1: all the way).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub strength: f32,
}
```

<sub>Module `procgen` line 1599</sub>
