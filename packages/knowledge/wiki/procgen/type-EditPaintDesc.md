<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditPaintDesc"></a>

### `EditPaintDesc` (desc struct)

Paints one material layer into the terrain's paint overlay inside an area, easing out over `falloff`: laid over the materials, as the roads' and plots' paint is.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `area` | `EditShape` | `{}` | — | — | — | Where. |
| `falloff` | `number` | `0` | ≥ 0 | `m` | — | Metres beyond the outline over which it eases out (0: a hard edge). |
| `layer` | `number` | `0` | ≤ 15 | — | — | The terrain layer (0 to 15). |
| `strength` | `number` | `1` | 0 … 1 | `ratio` | — | How far toward that layer alone (1: all the way). |

```rust
/// Paints one material layer into the terrain's paint overlay inside an area, easing out over `falloff`: laid over the materials, as the roads' and plots' paint is.
#[og::desc]
pub struct EditPaintDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which it eases out (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// The terrain layer (0 to 15).
    #[og::max(15)]
    pub layer: u32,
    /// How far toward that layer alone (1: all the way).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub strength: f32,
}
```

<sub>Module `procgen` line 1645</sub>
