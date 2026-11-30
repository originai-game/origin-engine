<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditFlattenDesc"></a>

### `EditFlattenDesc` (desc struct)

Flattens the ground inside an area toward one height, easing out over `falloff`: a building pad, a camp, a plaza.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `area` | `EditShape` | `{}` | — | — | — | Where. |
| `falloff` | `number` | `0` | ≥ 0 | `m` | — | Metres beyond the outline over which it eases out (0: a hard edge). |
| `height` | `number \| null` | `null` | — | `m` | — | The height it flattens to; absent, the mean of the ground inside the outline as it stands, so the pad follows the land when the stages before it change. |
| `strength` | `number` | `1` | 0 … 1 | `ratio` | — | How far toward the height (1: all the way). |
| `side` | `EditFlattenSide` | `"both"` | — | — | — | Which way it moves the ground. |

```rust
/// Flattens the ground inside an area toward one height, easing out over `falloff`: a building pad, a camp, a plaza.
#[og::desc]
pub struct EditFlattenDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which it eases out (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// The height it flattens to; absent, the mean of the ground inside the outline as it stands, so the pad follows the land when the stages before it change.
    #[og::unit(m)]
    pub height: Option<f32>,
    /// How far toward the height (1: all the way).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub strength: f32,
    /// Which way it moves the ground.
    pub side: EditFlattenSide,
}
```

<sub>Module `procgen` line 1594</sub>
