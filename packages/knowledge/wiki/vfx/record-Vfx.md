<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`vfx`](../vfx.md) · [index](../index.md)

<a id="record-Vfx"></a>

### `og.Vfx` (component)

Plays a composed effect at the entity's MatrixWorld from startTick (og.vfx.spawn makes one in a call).

Token `og.Vfx`, registered under the schema name `og.Vfx`; its value type is `Vfx`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `asset` | `VfxAsset` | `0` | — | — | — | The effect (og.load.vfx); 0 plays nothing. |
| `seed` | `number` | `0` | — | — | — | Its random seed: what `random` values, emitters and sound pitches pick (instances with different seeds differ). |
| `startTick` | `number` | `4294967295` | — | `tick` | — | The tick it started: write the tick (`world.tick`) to play it, or to play it again. Its default, never written, waits: an effect spawned ahead of its use plays nothing until a tick is written. |
| `scale` | `number` | `1` | ≥ 0 | — | — | Its size: offsets, meshes, trails, beams, lights' reach, decals and glows scale with it; its emitters are placed and shaped by the scaled transform. |
| `tint` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Multiplies the colour of everything it draws (linear; above 1 brightens). |
| `emission` | `number` | `1` | 0 … 1 | — | — | The share of its emitters' particles that are born (0 to 1): 0.5 draws half the sparks and smoke of the same effect, each emitter thinned by its own pick, so a smaller fire or a distant one costs less. |
| `hue` | `number` | `0` | — | `rad` | — | Turns the hue of everything it draws, about the grey axis after its tint: the same fire blue for ice (about 3.1) or green for poison; white, grey and black stay. Trails', beams' and decals' textures keep their colours. |
| `params` | `readonly number[]` | `[]` | — | — | a list of at most 4 `f32` (`List.f32.4`): reads a frozen copy, writes a whole array | Its values of the effect's `param` lines, in the order declared (og.vfx.info's params); past the list's length a param's default. Elements read them with `when` and `amount` (file:vfx): one file, a critical hit or a weaker cast. |
| `despawn` | `boolean` | `true` | — | — | — | Despawn the entity on the tick after a non-looping effect ends. |
| `layers` | `number` | `1` | — | — | — | Three.js layers, as Mesh.layers: its emitters and effect meshes are drawn by cameras whose masks share a bit with it. |
| `ran` | `number` | `4294967295` | — | `tick` | read only | Written by og.vfx: the last tick it ran this effect through (its events, shakes and sounds up to there are sent). Writing startTick again plays it from the start. |
| `elapsed` | `number` | `0` | — | `s` | read only | Written by og.vfx: scaled seconds elapsed since startTick (advances with the entity's og.TimeGroup). |

```rust
/// Plays a composed effect at the entity's MatrixWorld from startTick (og.vfx.spawn makes one in a call).
#[og::component]
pub struct Vfx {
    /// The effect (og.load.vfx); 0 plays nothing.
    pub asset: VfxAsset,
    /// Its random seed: what `random` values, emitters and sound pitches pick (instances with different seeds differ).
    pub seed: u32,
    /// The tick it started: write the tick (`world.tick`) to play it, or to play it again. Its default, never written, waits: an effect spawned ahead of its use plays nothing until a tick is written.
    #[og::default(4294967295)]
    #[og::unit(tick)]
    pub startTick: u32,
    /// Its size: offsets, meshes, trails, beams, lights' reach, decals and glows scale with it; its emitters are placed and shaped by the scaled transform.
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Multiplies the colour of everything it draws (linear; above 1 brightens).
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// The share of its emitters' particles that are born (0 to 1): 0.5 draws half the sparks and smoke of the same effect, each emitter thinned by its own pick, so a smaller fire or a distant one costs less.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub emission: f32,
    /// Turns the hue of everything it draws, about the grey axis after its tint: the same fire blue for ice (about 3.1) or green for poison; white, grey and black stay. Trails', beams' and decals' textures keep their colours.
    #[og::unit(rad)]
    pub hue: f32,
    /// Its values of the effect's `param` lines, in the order declared (og.vfx.info's params); past the list's length a param's default. Elements read them with `when` and `amount` (file:vfx): one file, a critical hit or a weaker cast.
    pub params: List<f32, 4>,
    /// Despawn the entity on the tick after a non-looping effect ends.
    #[og::default(true)]
    pub despawn: bool,
    /// Three.js layers, as Mesh.layers: its emitters and effect meshes are drawn by cameras whose masks share a bit with it.
    #[og::default(1)]
    pub layers: u32,
    /// Written by og.vfx: the last tick it ran this effect through (its events, shakes and sounds up to there are sent). Writing startTick again plays it from the start.
    #[og::default(4294967295)]
    #[og::unit(tick)]
    #[og::readonly]
    pub ran: u32,
    /// Written by og.vfx: scaled seconds elapsed since startTick (advances with the entity's og.TimeGroup).
    #[og::unit(s)]
    #[og::readonly]
    pub elapsed: f32,
}
```

<sub>Module `vfx` line 13</sub>
