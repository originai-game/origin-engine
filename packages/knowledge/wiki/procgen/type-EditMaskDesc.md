<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditMaskDesc"></a>

### `EditMaskDesc` (desc struct)

Where an edit layer acts: inside any of its areas (everywhere with none), or outside them all when inverted, times bands of the height and slope of the ground the layer receives.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `areas` | `readonly EditShape[]` | `[]` | — | — | — | The areas; empty, everywhere. |
| `falloff` | `number` | `0` | ≥ 0 | `m` | — | Metres beyond each area's outline over which it eases out. |
| `invert` | `boolean` | `false` | — | — | — | Acts outside the areas instead. |
| `minHeight` | `number` | `-1000000` | — | `m` | — | The lowest height it acts on. |
| `maxHeight` | `number` | `1000000` | — | `m` | — | The highest height it acts on. |
| `heightFade` | `number` | `0` | ≥ 0 | `m` | — | Metres past either height over which it fades out. |
| `minSlope` | `number` | `0` | 0 … 90 | `deg` | — | The gentlest slope it acts on. |
| `maxSlope` | `number` | `90` | 0 … 90 | `deg` | — | The steepest slope it acts on. |
| `slopeFade` | `number` | `0` | 0 … 90 | `deg` | — | Degrees past either slope over which it fades out. |

```rust
/// Where an edit layer acts: inside any of its areas (everywhere with none), or outside them all when inverted, times bands of the height and slope of the ground the layer receives.
#[og::desc]
pub struct EditMaskDesc {
    /// The areas; empty, everywhere.
    pub areas: List<EditShape>,
    /// Metres beyond each area's outline over which it eases out.
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// Acts outside the areas instead.
    pub invert: bool,
    /// The lowest height it acts on.
    #[og::default(-1000000)]
    #[og::unit(m)]
    pub minHeight: f32,
    /// The highest height it acts on.
    #[og::default(1000000)]
    #[og::unit(m)]
    pub maxHeight: f32,
    /// Metres past either height over which it fades out.
    #[og::min(0)]
    #[og::unit(m)]
    pub heightFade: f32,
    /// The gentlest slope it acts on.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub minSlope: f32,
    /// The steepest slope it acts on.
    #[og::default(90)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub maxSlope: f32,
    /// Degrees past either slope over which it fades out.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeFade: f32,
}
```

<sub>Module `procgen` line 1749</sub>
