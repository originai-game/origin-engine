<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Beam"></a>

### `og.Beam` (component)

A strip from the entity's position to `end` whose texture scrolls with the tick: lasers, tethers, lightning (jitter).

Also known as: laser beam, laser, LineRenderer, tether, lightning bolt

Token `og.Beam`, registered under the schema name `og.Beam`; its value type is `Beam`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `end` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | The far end, in world space. |
| `width` | `number` | `0.1` | ≥ 0 | `m` | tunable | The beam's width. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The linear colour; above 1 blooms. |
| `opacity` | `number` | `1` | 0 … 1 | — | — | The alpha. |
| `target` | `Entity` | `0` | — | — | — | An entity the far end follows (a tether's other end, a laser on its mark): its position each frame instead of `end`. 0 uses `end`; a despawned target draws no beam. |
| `texture` | `Texture` | `0` | — | — | — | A texture along the beam; 0 is solid. |
| `effect` | `EffectMaterial` | `0` | — | — | — | An effect material (og.load.effect) it is drawn with instead of its texture. 0 none. |
| `uvTile` | `number` | `1` | ≥ 0 | `m` | — | The texture repeats every this many world units along the beam, as a trail's; 0 stretches it once from the entity to `end`. |
| `scroll` | `number` | `0` | — | — | tunable | Texture scroll in repeats per second (a whole beam is one repeat when uvTile is 0). |
| `segments` | `number` | `1` | 1 … 64 | — | — | Segments: 1 is straight, more let jitter bend it. |
| `jitter` | `number` | `0` | ≥ 0 | `m` | — | Sideways jitter in world units, new every tick (lightning). |
| `seed` | `number` | `0` | — | — | — | The jitter's seed. |
| `blend` | `Blend` | `"additive"` | — | — | — | Additive (the default: a glowing streak) or alpha blended (smoke, tyre marks). |

```rust
/// A strip from the entity's position to `end` whose texture scrolls with the tick: lasers, tethers, lightning (jitter).
#[og::aliases("laser beam, laser, LineRenderer, tether, lightning bolt")]
#[og::component]
pub struct Beam {
    /// The far end, in world space.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub end: Vector3,
    /// The beam's width.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// The linear colour; above 1 blooms.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// An entity the far end follows (a tether's other end, a laser on its mark): its position each frame instead of `end`. 0 uses `end`; a despawned target draws no beam.
    pub target: Entity,
    /// A texture along the beam; 0 is solid.
    pub texture: Texture,
    /// An effect material (og.load.effect) it is drawn with instead of its texture. 0 none.
    pub effect: EffectMaterial,
    /// The texture repeats every this many world units along the beam, as a trail's; 0 stretches it once from the entity to `end`.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub uvTile: f32,
    /// Texture scroll in repeats per second (a whole beam is one repeat when uvTile is 0).
    #[og::tunable]
    pub scroll: f32,
    /// Segments: 1 is straight, more let jitter bend it.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(64)]
    pub segments: u32,
    /// Sideways jitter in world units, new every tick (lightning).
    #[og::min(0)]
    #[og::unit(m)]
    pub jitter: f32,
    /// The jitter's seed.
    pub seed: u32,
    /// Additive (the default: a glowing streak) or alpha blended (smoke, tyre marks).
    #[og::default(additive)]
    pub blend: Blend,
}
```

<sub>Module `render` line 2695</sub>
