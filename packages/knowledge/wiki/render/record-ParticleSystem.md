<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-ParticleSystem"></a>

### `og.ParticleSystem` (component)

Emits particles from an og.load.emitter asset at the entity's MatrixWorld. The renderer simulates them from (seed, startTick, the tick), so they are deterministic and replay, and they never feed back into the simulation; with og.TimeGroup they run at the group's scale, read as the frame is drawn. An emitter's `collision` line bounces them off the drawn depth or the scene's colliders. An emitter with an `events` line is simulated in the tick once the game names og.ParticleEvent, so gameplay reads the particles shown, and snapshots carry them.

Token `og.ParticleSystem`, registered under the schema name `og.ParticleSystem`; its value type is `ParticleSystem`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `emitter` | `ParticleEmitter` | `0` | — | — | — | The emitter asset; 0 draws nothing. |
| `seed` | `number` | `0` | — | — | — | The random seed: systems with different seeds differ. |
| `startTick` | `number` | `4294967295` | — | `tick` | — | The tick emission started: write the tick (`world.tick`) to fire a one-shot burst, or to restart one. Its default, PARTICLES_ARMED, is never written: a looping emitter emits as if started at tick 0, a one-shot (`looping false`) emits nothing until a tick is written. |
| `stopTick` | `number` | `0` | — | — | — | The tick emission stops (the particles live out); 0 keeps emitting while the emitter loops. |
| `visible` | `boolean` | `true` | — | — | — | Whether it is drawn (a hidden system loses its particles). |
| `layers` | `number` | `1` | — | — | — | Three.js layers, as Mesh.layers: its particles (billboards and 2D sprite particles alike) are drawn by the cameras whose masks share a bit with it (og.Camera, og.CameraView, og.Mirror). |
| `tint` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Multiplies the colour of the system's particles (linear; above 1 brightens). |
| `emission` | `number` | `1` | 0 … 1 | — | — | The share of the emitter's particles that are born (0 to 1): 0 pauses new spawns while living particles play out. |
| `hue` | `number` | `0` | — | `rad` | — | Turns the hue of the system's particles about the grey axis after `tint`: the same fire blue for ice (~3.1) or green for poison. |

```rust
/// Emits particles from an og.load.emitter asset at the entity's MatrixWorld. The renderer simulates them from (seed, startTick, the tick), so they are deterministic and replay, and they never feed back into the simulation; with og.TimeGroup they run at the group's scale, read as the frame is drawn. An emitter's `collision` line bounces them off the drawn depth or the scene's colliders. An emitter with an `events` line is simulated in the tick once the game names og.ParticleEvent, so gameplay reads the particles shown, and snapshots carry them.
#[og::component]
pub struct ParticleSystem {
    /// The emitter asset; 0 draws nothing.
    pub emitter: ParticleEmitter,
    /// The random seed: systems with different seeds differ.
    pub seed: u32,
    /// The tick emission started: write the tick (`world.tick`) to fire a one-shot burst, or to restart one. Its default, PARTICLES_ARMED, is never written: a looping emitter emits as if started at tick 0, a one-shot (`looping false`) emits nothing until a tick is written.
    #[og::default(4294967295)]
    #[og::unit(tick)]
    pub startTick: u32,
    /// The tick emission stops (the particles live out); 0 keeps emitting while the emitter loops.
    pub stopTick: u32,
    /// Whether it is drawn (a hidden system loses its particles).
    #[og::default(true)]
    pub visible: bool,
    /// Three.js layers, as Mesh.layers: its particles (billboards and 2D sprite particles alike) are drawn by the cameras whose masks share a bit with it (og.Camera, og.CameraView, og.Mirror).
    #[og::default(1)]
    pub layers: u32,
    /// Multiplies the colour of the system's particles (linear; above 1 brightens).
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// The share of the emitter's particles that are born (0 to 1): 0 pauses new spawns while living particles play out.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub emission: f32,
    /// Turns the hue of the system's particles about the grey axis after `tint`: the same fire blue for ice (~3.1) or green for poison.
    #[og::unit(rad)]
    pub hue: f32,
}
```

<sub>Module `render` line 2550</sub>
