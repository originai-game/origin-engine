<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-ReflectionProbe"></a>

### `og.ReflectionProbe` (component)

A local reflection: a cube of what is around the entity's position, sampled by every lit surface inside its box with box projection (a room's walls reflect where they are, not at infinity), fading into the environment map over og.Volume.fade past the box's faces. The box is the og.Volume on its entity, as the world's axes bound it; none: everywhere, as at infinity. Overlapping probes: the smallest wins. The cube is rendered from the probe's position without it and without the probes' own reflections, and holds the light as it reaches surfaces.

Token `og.ReflectionProbe`, registered under the schema name `og.ReflectionProbe`; its value type is `ReflectionProbe`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `resolution` | `number` | `128` | 16 … 1024 | — | — | The side of each cube face in texels; it is rounded to a power of two. |
| `mode` | `ReflectionProbeMode` | `"baked"` | — | — | — | baked (rendered once, or loaded from `og bake probes`) or realtime (every intervalTicks ticks). |
| `intervalTicks` | `number` | `30` | ≥ 1 | `ticks` | — | With realtime: ticks between updates (1 is every frame). |
| `intensity` | `number` | `1` | ≥ 0 | — | tunable | A multiplier on the probe's light. |
| `visible` | `boolean` | `true` | — | — | — | Whether it is sampled. |

```rust
/// A local reflection: a cube of what is around the entity's position, sampled by every lit surface inside its box with box projection (a room's walls reflect where they are, not at infinity), fading into the environment map over og.Volume.fade past the box's faces. The box is the og.Volume on its entity, as the world's axes bound it; none: everywhere, as at infinity. Overlapping probes: the smallest wins. The cube is rendered from the probe's position without it and without the probes' own reflections, and holds the light as it reaches surfaces.
#[og::component]
pub struct ReflectionProbe {
    /// The side of each cube face in texels; it is rounded to a power of two.
    #[og::default(128)]
    #[og::min(16)]
    #[og::max(1024)]
    pub resolution: u32,
    /// baked (rendered once, or loaded from `og bake probes`) or realtime (every intervalTicks ticks).
    pub mode: ReflectionProbeMode,
    /// With realtime: ticks between updates (1 is every frame).
    #[og::default(30)]
    #[og::min(1)]
    #[og::unit(ticks)]
    pub intervalTicks: u32,
    /// A multiplier on the probe's light.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Whether it is sampled.
    #[og::default(true)]
    pub visible: bool,
}
```

<sub>Module `render` line 3421</sub>
