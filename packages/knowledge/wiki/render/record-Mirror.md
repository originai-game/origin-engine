<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Mirror"></a>

### `og.Mirror` (component)

A planar mirror: the main camera reflected in the entity's xy plane (its local +Z the mirror's facing side), drawn into target fitted to a width by height rect centred on the entity, as a mirrored og.CameraView. Give the mirror's mesh (an og.render.planeGeometry of the same size) a material that reads the target: an hdr target as emissiveMap with color black, or an ldr target as an unlit map. Nothing behind the glass is drawn; seen from behind, it draws nothing.

Token `og.Mirror`, registered under the schema name `og.Mirror`; its value type is `Mirror`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `RenderTarget` | `0` | — | — | — | The target it draws into. |
| `width` | `number` | `1` | ≥ 0.001 | `m` | — | The mirror's width along the entity's local +X. |
| `height` | `number` | `1` | ≥ 0.001 | `m` | — | Its height along local +Y. |
| `layers` | `number` | `1` | — | — | — | Three.js layers it reflects, as og.Camera.layers. |
| `everyTicks` | `number` | `1` | — | — | — | Draw once every this many ticks, as CameraView.everyTicks. |
| `active` | `boolean` | `true` | — | — | — | Whether it draws. |

```rust
/// A planar mirror: the main camera reflected in the entity's xy plane (its local +Z the mirror's facing side), drawn into target fitted to a width by height rect centred on the entity, as a mirrored og.CameraView. Give the mirror's mesh (an og.render.planeGeometry of the same size) a material that reads the target: an hdr target as emissiveMap with color black, or an ldr target as an unlit map. Nothing behind the glass is drawn; seen from behind, it draws nothing.
#[og::component]
pub struct Mirror {
    /// The target it draws into.
    pub target: RenderTarget,
    /// The mirror's width along the entity's local +X.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f32,
    /// Its height along local +Y.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f32,
    /// Three.js layers it reflects, as og.Camera.layers.
    #[og::default(1)]
    pub layers: u32,
    /// Draw once every this many ticks, as CameraView.everyTicks.
    #[og::default(1)]
    pub everyTicks: u32,
    /// Whether it draws.
    #[og::default(true)]
    pub active: bool,
}
```

<sub>Module `render` line 4828</sub>
