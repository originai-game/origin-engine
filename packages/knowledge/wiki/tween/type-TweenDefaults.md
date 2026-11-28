<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-TweenDefaults"></a>

### `TweenDefaults` (desc struct)

What a timeline's tweens take when they leave it out (GSAP's `defaults`).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `component` | `AnyComponent \| null` | `null` | — | — | — | The component; null is og.Transform. |
| `duration` | `number` | `0.3` | ≥ 0 | `s` | — | Seconds per cycle. |
| `ease` | `Ease` | `"power1.out"` | — | — | — | The curve. |

```rust
/// What a timeline's tweens take when they leave it out (GSAP's `defaults`).
#[og::desc]
pub struct TweenDefaults {
    /// The component; null is og.Transform.
    pub component: Option<AnyComponent>,
    /// Seconds per cycle.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// The curve.
    pub ease: Ease,
}
```

<sub>Module `tween` line 202</sub>
