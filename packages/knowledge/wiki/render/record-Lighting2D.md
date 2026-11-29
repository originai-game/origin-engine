<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Lighting2D"></a>

### `og.Lighting2D` (resource)

2D lighting of the sprite layers minLayer to maxLayer (sprites, 2D particles and og.Tilemap layers there, a map layer unless its `lit` property is false): their colour is multiplied by ambient plus every Light2D reaching the pixel, shadowed by Occluder2Ds and sprites with castShadow. A texture with a normal map (`normal auto` or `normal "file.png"` in its import settings' texture block) is shaded by where its surface faces each light, which stands Light2D.height above the plane; a flat area keeps exactly the light it had. Other layers (and the overlay) are drawn as authored. Off by default.

Token `og.Lighting2D`, registered under the schema name `og.Lighting2D`; its value type is `Lighting2D`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `enabled` | `boolean` | `false` | — | — | — | Light the layers. |
| `ambient` | `Color` | `{ r: 0.15, g: 0.15, b: 0.15 }` | — | — | — | Light everywhere (0 is darkness outside the lights). |
| `minLayer` | `number` | `-1000000` | — | — | — | The lowest lit sprite layer. |
| `maxLayer` | `number` | `99` | — | — | — | The highest lit sprite layer (above it: UI and HUD layers stay unlit). |
| `resolution` | `number` | `0.5` | 0.25 … 1 | — | — | The light map's resolution as a fraction of the target. |
| `shadowAngles` | `number` | `1024` | 64 … 4096 | — | — | The angular resolution of each shadow-casting light's shadow: how many directions around it are traced against the occluders (more keeps a small occluder far from a large light sharp, at more cost). |

```rust
/// 2D lighting of the sprite layers minLayer to maxLayer (sprites, 2D particles and og.Tilemap layers there, a map layer unless its `lit` property is false): their colour is multiplied by ambient plus every Light2D reaching the pixel, shadowed by Occluder2Ds and sprites with castShadow. A texture with a normal map (`normal auto` or `normal "file.png"` in its import settings' texture block) is shaded by where its surface faces each light, which stands Light2D.height above the plane; a flat area keeps exactly the light it had. Other layers (and the overlay) are drawn as authored. Off by default.
#[og::resource]
pub struct Lighting2D {
    /// Light the layers.
    pub enabled: bool,
    /// Light everywhere (0 is darkness outside the lights).
    #[og::default(0.15, 0.15, 0.15)]
    pub ambient: Color,
    /// The lowest lit sprite layer.
    #[og::default(-1000000)]
    pub minLayer: i32,
    /// The highest lit sprite layer (above it: UI and HUD layers stay unlit).
    #[og::default(99)]
    pub maxLayer: i32,
    /// The light map's resolution as a fraction of the target.
    #[og::default(0.5)]
    #[og::min(0.25)]
    #[og::max(1)]
    pub resolution: f32,
    /// The angular resolution of each shadow-casting light's shadow: how many directions around it are traced against the occluders (more keeps a small occluder far from a large light sharp, at more cost).
    #[og::default(1024)]
    #[og::min(64)]
    #[og::max(4096)]
    pub shadowAngles: u32,
}
```

<sub>Module `render` line 2369</sub>
