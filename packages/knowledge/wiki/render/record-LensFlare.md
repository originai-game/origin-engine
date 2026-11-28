<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-LensFlare"></a>

### `og.LensFlare` (resource)

Lens flare, as Filament's screen-space flare (after John Chapman): ghosts and a halo of the bright parts of the bloom chain's first level mirrored through the frame's centre, plus ghosts of the sun and up to seven point and spot lights weighted by how much of each the depth shows, added before the tone curve in exposed light, after bloom and TAA, at a quarter of the frame.

Off by default. Read after each tick; it never feeds back into the simulation, and a world that never names this resource keeps the type table, saves and hash it had without it.

Token `og.LensFlare`, registered under the schema name `og.LensFlare`; its value type is `LensFlare`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `enabled` | `boolean` | `false` | — | — | — | Draw the lens flare. |
| `intensity` | `number` | `0.1` | ≥ 0 | — | tunable | How much of the flare is added (Filament adds its flare at its bloom strength, 0.1). |
| `ghosts` | `number` | `4` | 0 … 16 | — | — | Ghosts per bright spot, along the line through the centre of the frame; 0 is none. |
| `ghostSpacing` | `number` | `0.6` | 0 … 1 | — | tunable | How far apart the ghosts are, as a fraction of the way to the centre. |
| `ghostThreshold` | `number` | `10` | ≥ 0 | — | tunable | The exposed brightness above which a spot casts ghosts (each screen-space tap clamps at 1, display white; a source's own ghosts stay in proportion to its light). |
| `haloRadius` | `number` | `0.28` | 0 … 0.5 | — | tunable | The halo ring's radius, as a fraction of the frame's height. |
| `haloThickness` | `number` | `0.1` | ≥ 0 | — | tunable | The halo ring's thickness, as a fraction of the frame's height; 0 is no halo. |
| `haloThreshold` | `number` | `10` | ≥ 0 | — | tunable | The exposed brightness above which a spot feeds the halo. |
| `chromaticAberration` | `number` | `0.001` | ≥ 0 | — | tunable | How far the screen-space ghosts' red and blue split along the line to the centre, as a fraction of the frame (Filament's default is 0.005). Each ghost also takes one coating tint, amber, teal and violet in turn. |
| `starburst` | `boolean` | `true` | — | — | — | Filament's starburst: the halo streaked by an angular pattern round the centre of the frame that turns as the camera turns (Filament streaks the whole flare; here the ghosts stay smooth discs). |
| `sun` | `number` | `1` | ≥ 0 | — | tunable | The sun's own flare: a disc of the sun's size in the sky (0.27 degrees without a drawn disc), weighted by the share of it the depth shows as sky; the sky round it is kept out of the screen-space ghosts. 0 is none (no ghosts of the sun at all); 1 lets its ghosts reach full strength. |
| `lights` | `number` | `1` | ≥ 0 | — | tunable | The point and spot lights' own flares: each a 0.2 m disc of the light's radiance at its position (a spot only seen from inside its cone), hidden where the depth lies more than 0.2 m in front of it; its bulb is kept out of the screen-space ghosts. 0 is none. |

```rust
/// Lens flare, as Filament's screen-space flare (after John Chapman): ghosts and a halo of the bright parts of the bloom chain's first level mirrored through the frame's centre, plus ghosts of the sun and up to seven point and spot lights weighted by how much of each the depth shows, added before the tone curve in exposed light, after bloom and TAA, at a quarter of the frame.
/// Off by default. Read after each tick; it never feeds back into the simulation, and a world that never names this resource keeps the type table, saves and hash it had without it.
#[og::resource]
pub struct LensFlare {
    /// Draw the lens flare.
    pub enabled: bool,
    /// How much of the flare is added (Filament adds its flare at its bloom strength, 0.1).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Ghosts per bright spot, along the line through the centre of the frame; 0 is none.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(16)]
    pub ghosts: u32,
    /// How far apart the ghosts are, as a fraction of the way to the centre.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub ghostSpacing: f32,
    /// The exposed brightness above which a spot casts ghosts (each screen-space tap clamps at 1, display white; a source's own ghosts stay in proportion to its light).
    #[og::default(10)]
    #[og::min(0)]
    #[og::tunable]
    pub ghostThreshold: f32,
    /// The halo ring's radius, as a fraction of the frame's height.
    #[og::default(0.28)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::tunable]
    pub haloRadius: f32,
    /// The halo ring's thickness, as a fraction of the frame's height; 0 is no halo.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::tunable]
    pub haloThickness: f32,
    /// The exposed brightness above which a spot feeds the halo.
    #[og::default(10)]
    #[og::min(0)]
    #[og::tunable]
    pub haloThreshold: f32,
    /// How far the screen-space ghosts' red and blue split along the line to the centre, as a fraction of the frame (Filament's default is 0.005). Each ghost also takes one coating tint, amber, teal and violet in turn.
    #[og::default(0.001)]
    #[og::min(0)]
    #[og::tunable]
    pub chromaticAberration: f32,
    /// Filament's starburst: the halo streaked by an angular pattern round the centre of the frame that turns as the camera turns (Filament streaks the whole flare; here the ghosts stay smooth discs).
    #[og::default(true)]
    pub starburst: bool,
    /// The sun's own flare: a disc of the sun's size in the sky (0.27 degrees without a drawn disc), weighted by the share of it the depth shows as sky; the sky round it is kept out of the screen-space ghosts. 0 is none (no ghosts of the sun at all); 1 lets its ghosts reach full strength.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub sun: f32,
    /// The point and spot lights' own flares: each a 0.2 m disc of the light's radiance at its position (a spot only seen from inside its cone), hidden where the depth lies more than 0.2 m in front of it; its bulb is kept out of the screen-space ghosts. 0 is none.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub lights: f32,
}
```

<sub>Module `render` line 1693</sub>
