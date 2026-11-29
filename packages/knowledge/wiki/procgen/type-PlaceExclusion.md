<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlaceExclusion"></a>

### `PlaceExclusion` (desc struct)

Where a PlaceLayer places nothing. Points are world x and z (a Vector2's y is z), in metres.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `PlaceExclusionKind` | `"mask"` | — | — | — | What it keeps clear. |
| `field` | `number` | `0` | — | — | — | mask: the field, its index in PlaceDesc.fields. |
| `threshold` | `number` | `0.5` | — | — | — | mask: clear where the field is at least this. |
| `points` | `readonly Vector2[]` | `[]` | — | — | — | circle: its centre; polygon: its corners; path: its points. |
| `size` | `number` | `0` | ≥ 0 | `m` | — | circle: its radius; path: its width. |

```rust
/// Where a PlaceLayer places nothing. Points are world x and z (a Vector2's y is z), in metres.
#[og::desc]
pub struct PlaceExclusion {
    /// What it keeps clear.
    pub kind: PlaceExclusionKind,
    /// mask: the field, its index in PlaceDesc.fields.
    pub field: u32,
    /// mask: clear where the field is at least this.
    #[og::default(0.5)]
    pub threshold: f32,
    /// circle: its centre; polygon: its corners; path: its points.
    pub points: List<Vector2>,
    /// circle: its radius; path: its width.
    #[og::min(0)]
    #[og::unit(m)]
    pub size: f32,
}
```

<sub>Module `procgen` line 255</sub>
