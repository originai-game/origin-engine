<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerracesDesc"></a>

### `TerracesDesc` (desc struct)

Steps of `step` metres counted from `base`, each rising over the last `blend` of its step and over at least `run` metres across the ground.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `base` | `number` | `0` | — | `m` | — | The height the steps count from (a noise source's minHeight keeps its lowest sample on a step). |
| `step` | `number` | `10` | 0.001 … 1000000 | `m` | — | Step height. |
| `blend` | `number` | `0.4` | 0 … 1 | — | — | The rising share of each step. |
| `run` | `number` | `0` | 0 … 1000000 | `m` | — | The least width of a riser across the ground: where the slope would squeeze a riser narrower, it takes more of its step (all of it where the ground is too steep for the step). Two samples' spacing or more keeps a riser a ramp the mesh draws without a sawtooth lip; 0 keeps blend alone. |

```rust
/// Steps of `step` metres counted from `base`, each rising over the last `blend` of its step and over at least `run` metres across the ground.
#[og::desc]
pub struct TerracesDesc {
    /// The height the steps count from (a noise source's minHeight keeps its lowest sample on a step).
    #[og::unit(m)]
    pub base: f32,
    /// Step height.
    #[og::default(10)]
    #[og::min(0.001)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub step: f32,
    /// The rising share of each step.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    pub blend: f32,
    /// The least width of a riser across the ground: where the slope would squeeze a riser narrower, it takes more of its step (all of it where the ground is too steep for the step). Two samples' spacing or more keeps a riser a ramp the mesh draws without a sawtooth lip; 0 keeps blend alone.
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub run: f32,
}
```

<sub>Module `procgen` line 1210</sub>
