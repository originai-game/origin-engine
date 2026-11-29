<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-MaterialBand"></a>

### `MaterialBand` (desc struct)

One condition of a material rule: its input inside [min, max], fading to nothing over `fade` beyond each end. `breakup` (in the input's unit) adds that input's own world-space noise first, so the edge wanders instead of tracing the field's contour; every band on one input shares its noise, so two rules meeting there move together.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `input` | `MaterialInput` | `"height"` | — | — | — | The field it reads. |
| `min` | `number` | `-1000000` | — | — | — | The lowest value inside. |
| `max` | `number` | `1000000` | — | — | — | The highest value inside. |
| `fade` | `number` | `0` | ≥ 0 | — | — | How far past each end it fades out (smoothstep; 0 is a hard edge). |
| `breakup` | `number` | `0` | — | — | — | Amplitude of the input's breakup noise added before the band reads it (0: none). |

```rust
/// One condition of a material rule: its input inside [min, max], fading to nothing over `fade` beyond each end. `breakup` (in the input's unit) adds that input's own world-space noise first, so the edge wanders instead of tracing the field's contour; every band on one input shares its noise, so two rules meeting there move together.
#[og::desc]
pub struct MaterialBand {
    /// The field it reads.
    pub input: MaterialInput,
    /// The lowest value inside.
    #[og::default(-1000000)]
    pub min: f32,
    /// The highest value inside.
    #[og::default(1000000)]
    pub max: f32,
    /// How far past each end it fades out (smoothstep; 0 is a hard edge).
    #[og::min(0)]
    pub fade: f32,
    /// Amplitude of the input's breakup noise added before the band reads it (0: none).
    pub breakup: f32,
}
```

<sub>Module `procgen` line 1047</sub>
