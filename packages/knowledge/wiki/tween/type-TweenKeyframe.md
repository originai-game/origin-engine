<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-TweenKeyframe"></a>

### `TweenKeyframe` (desc struct)

One step of a tween's keyframes: from where the step before ended to `to`.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `to` | `number \| readonly number[] \| null` | `null` | — | — | — | The value at the step's end: one number for every lane, or a list, one per lane. Required: a step without one is refused. |
| `duration` | `number \| null` | `null` | — | `s` | — | Seconds; null takes the tween's. |
| `ease` | `Ease \| null` | `null` | — | — | — | The curve; null takes the tween's. |
| `delay` | `number` | `0` | ≥ 0 | `s` | — | Seconds after the step before. |

```rust
/// One step of a tween's keyframes: from where the step before ended to `to`.
#[og::desc]
pub struct TweenKeyframe {
    /// The value at the step's end: one number for every lane, or a list, one per lane. Required: a step without one is refused.
    pub to: Option<OneOf<f32, List<f32>>>,
    /// Seconds; null takes the tween's.
    #[og::unit(s)]
    pub duration: Option<f32>,
    /// The curve; null takes the tween's.
    pub ease: Option<Ease>,
    /// Seconds after the step before.
    #[og::min(0)]
    #[og::unit(s)]
    pub delay: f32,
}
```

<sub>Module `tween` line 270</sub>
