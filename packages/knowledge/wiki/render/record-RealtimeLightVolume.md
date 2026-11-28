<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-RealtimeLightVolume"></a>

### `og.RealtimeLightVolume` (component)

Relights the LightVolume on the same entity while the game runs: each probe captures the scene around it (six small views), a few a frame, following moving lights, doors and the sun, gaining a bounce each sweep. Shiny surfaces inside reflect the probes' light, not the sky.

Until every probe is relit, and while GlobalIllumination.allowed is false, the box takes its LightVolume's baked probes, else the sky's. Realtime probes win over baked ones; static models keep their lightmaps. Up to eight volumes are drawn. Presentation only; a world that never names it keeps its type table, saves and hash.

Token `og.RealtimeLightVolume`, registered under the schema name `og.RealtimeLightVolume`; its value type is `RealtimeLightVolume`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `updatesPerFrame` | `number` | `2` | ≤ 8 | — | — | Probes relit a frame once every one has been (at most 8 a frame over every volume; the first sweep takes 8). 0 relights them once and keeps them: a bake at run time. |
| `intensity` | `number` | `1` | ≥ 0 | — | tunable | A multiplier on the light its probes capture; 1 is physical. |

```rust
/// Relights the LightVolume on the same entity while the game runs: each probe captures the scene around it (six small views), a few a frame, following moving lights, doors and the sun, gaining a bounce each sweep. Shiny surfaces inside reflect the probes' light, not the sky.
/// Until every probe is relit, and while GlobalIllumination.allowed is false, the box takes its LightVolume's baked probes, else the sky's. Realtime probes win over baked ones; static models keep their lightmaps. Up to eight volumes are drawn. Presentation only; a world that never names it keeps its type table, saves and hash.
#[og::component]
#[og::split(render3d)]
pub struct RealtimeLightVolume {
    /// Probes relit a frame once every one has been (at most 8 a frame over every volume; the first sweep takes 8). 0 relights them once and keeps them: a bake at run time.
    #[og::default(2)]
    #[og::max(8)]
    pub updatesPerFrame: u32,
    /// A multiplier on the light its probes capture; 1 is physical.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
}
```

<sub>Module `render` line 4945</sub>
