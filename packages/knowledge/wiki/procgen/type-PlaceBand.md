<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlaceBand"></a>

### `PlaceBand` (desc struct)

A band of one of PlaceDesc.fields: 1 from `min` to `max`, falling linearly to 0 over `fade` past either end.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `field` | `number` | `0` | — | — | — | The field: its index in PlaceDesc.fields. |
| `min` | `number` | `0` | — | — | — | Where the band starts. |
| `max` | `number` | `0` | — | — | — | Where it ends. |
| `fade` | `number` | `0` | ≥ 0 | — | — | How far past either end it fades out; 0 is a hard edge. |

```rust
/// A band of one of PlaceDesc.fields: 1 from `min` to `max`, falling linearly to 0 over `fade` past either end.
#[og::desc]
pub struct PlaceBand {
    /// The field: its index in PlaceDesc.fields.
    pub field: u32,
    /// Where the band starts.
    pub min: f32,
    /// Where it ends.
    pub max: f32,
    /// How far past either end it fades out; 0 is a hard edge.
    #[og::min(0)]
    pub fade: f32,
}
```

<sub>Module `procgen` line 229</sub>
