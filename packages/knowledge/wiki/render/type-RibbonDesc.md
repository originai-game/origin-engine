<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RibbonDesc"></a>

### `RibbonDesc` (desc struct)

An explicit camera-facing strip through points, drawn this frame only (immediate mode, as og.render.sprite): submit it every tick it should show.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `points` | `readonly RibbonPoint[]` | `[]` | — | — | — | The points, in order (at least two). |
| `texture` | `Texture \| null` | `null` | — | — | — | A texture along the strip; null is solid. |
| `uvTile` | `number` | `0` | ≥ 0 | `m` | — | The texture repeats every this many world units; 0 stretches it once. |
| `blend` | `Blend` | `"additive"` | — | — | — | Additive (the default: a glowing streak) or alpha blended (smoke, tyre marks). |

```rust
/// An explicit camera-facing strip through points, drawn this frame only (immediate mode, as og.render.sprite): submit it every tick it should show.
#[og::desc]
pub struct RibbonDesc {
    /// The points, in order (at least two).
    pub points: List<RibbonPoint>,
    /// A texture along the strip; null is solid.
    pub texture: Option<Texture>,
    /// The texture repeats every this many world units; 0 stretches it once.
    #[og::min(0)]
    #[og::unit(m)]
    pub uvTile: f32,
    /// Additive (the default: a glowing streak) or alpha blended (smoke, tyre marks).
    #[og::default(additive)]
    pub blend: Blend,
}
```

<sub>Module `render` line 2770</sub>
