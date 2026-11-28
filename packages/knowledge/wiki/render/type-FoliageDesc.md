<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-FoliageDesc"></a>

### `FoliageDesc` (desc struct)

Leaf lighting. Zero keeps ordinary opaque-surface lighting; this does not enable glass transmission or change alpha coverage.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `translucency` | `number` | `0` | 0 … 1 | — | — | Thin-leaf backlighting tinted by the base colour and attenuated by the light's shadow. |
| `domeNormals` | `number` | `0` | 0 … 1 | — | — | Blend leaf normals towards the canopy dome, before normal mapping. Requires cooked foliage anchors. |

```rust
/// Leaf lighting. Zero keeps ordinary opaque-surface lighting; this does not enable glass transmission or change alpha coverage.
#[og::desc]
pub struct FoliageDesc {
    /// Thin-leaf backlighting tinted by the base colour and attenuated by the light's shadow.
    #[og::min(0)]
    #[og::max(1)]
    pub translucency: f32,
    /// Blend leaf normals towards the canopy dome, before normal mapping. Requires cooked foliage anchors.
    #[og::min(0)]
    #[og::max(1)]
    pub domeNormals: f32,
}
```

<sub>Module `render` line 300</sub>
