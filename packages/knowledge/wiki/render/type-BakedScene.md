<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-BakedScene"></a>

### `BakedScene` (struct)

One instantiated scene's baked lighting, as og.render.bakedLighting reports it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `scene` | `string` | `""` | — | — | — | The scene's canonical content id, such as `base/scenes/cornell`. |
| `baked` | `boolean` | `false` | — | — | — | Its lightmap and probes are loaded and drawn. |
| `reason` | `string` | `""` | — | — | — | Why not, when not: the scene has no bake (`og bake lightmaps` writes a checked file.lightmap declaration and binary pages), its bake is stale (a static model or the scene changed since; the reason names which), or RenderSettings.bakedLighting is off. Empty when baked. |
| `models` | `number` | `0` | — | — | — | Static model instances drawn with the lightmap. |
| `pages` | `number` | `0` | — | — | — | Lightmap pages (RGBA16F texture array layers). |
| `texels` | `number` | `0` | — | — | — | The pages' side in texels. |
| `volumes` | `number` | `0` | — | — | — | LightVolume grids its dynamic objects sample. |
| `probes` | `number` | `0` | — | — | — | Probes in those volumes. |

```rust
/// One instantiated scene's baked lighting, as og.render.bakedLighting reports it.
pub struct BakedScene {
    /// The scene's canonical content id, such as `base/scenes/cornell`.
    pub scene: String,
    /// Its lightmap and probes are loaded and drawn.
    pub baked: bool,
    /// Why not, when not: the scene has no bake (`og bake lightmaps` writes a checked file.lightmap declaration and binary pages), its bake is stale (a static model or the scene changed since; the reason names which), or RenderSettings.bakedLighting is off. Empty when baked.
    pub reason: String,
    /// Static model instances drawn with the lightmap.
    pub models: u32,
    /// Lightmap pages (RGBA16F texture array layers).
    pub pages: u32,
    /// The pages' side in texels.
    pub texels: u32,
    /// LightVolume grids its dynamic objects sample.
    pub volumes: u32,
    /// Probes in those volumes.
    pub probes: u32,
}
```

<sub>Module `render` line 4972</sub>
