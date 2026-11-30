<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditSmoothDesc"></a>

### `EditSmoothDesc` (desc struct)

Smooths the ground inside an area toward its local average (three box passes, about a Gaussian), easing out over `falloff`.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `area` | `EditShape` | `{}` | — | — | — | Where. |
| `falloff` | `number` | `0` | ≥ 0 | `m` | — | Metres beyond the outline over which it eases out (0: a hard edge). |
| `radius` | `number` | `4` | 0.001 … 10000 | `m` | — | How far each sample's average reaches. |
| `strength` | `number` | `1` | 0 … 1 | `ratio` | — | How far toward the average (1: all the way). |

```rust
/// Smooths the ground inside an area toward its local average (three box passes, about a Gaussian), easing out over `falloff`.
#[og::desc]
pub struct EditSmoothDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which it eases out (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// How far each sample's average reaches.
    #[og::default(4)]
    #[og::min(0.001)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub radius: f32,
    /// How far toward the average (1: all the way).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub strength: f32,
}
```

<sub>Module `procgen` line 1599</sub>
