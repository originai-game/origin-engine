<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`vfx`](../vfx.md) · [index](../index.md)

<a id="type-VfxSpawnDesc"></a>

### `VfxSpawnDesc` (desc struct)

Where and how og.vfx.spawn plays an effect.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `asset` | `VfxAsset` | `0` | — | — | — | The effect (og.load.vfx). |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where: in the world, or in the parent's space with a parent. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | Its turn, as position. |
| `parent` | `Entity \| null` | `null` | — | — | — | An entity to follow (a sword's tip, a character's chest): the effect's entity becomes its child, so it moves with it and despawns with it. |
| `scale` | `number` | `1` | ≥ 0 | — | — | Its size (og.Vfx.scale). |
| `tint` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Its tint (og.Vfx.tint). |
| `emission` | `number` | `1` | 0 … 1 | — | — | The share of its particles born (og.Vfx.emission). |
| `hue` | `number` | `0` | — | `rad` | — | Its hue turn (og.Vfx.hue). |
| `params` | `readonly number[]` | `[]` | — | — | — | Its params' values (og.Vfx.params; at most 4). |
| `seed` | `number` | `0` | — | — | — | Its seed (og.Vfx.seed); 0 takes one from the new entity's id, so each instance differs and a replay repeats it. |
| `delay` | `number` | `0` | ≥ 0 | `s` | — | Seconds before it starts (og.Vfx.startTick that many ticks on, rounded up): a chain of blasts spawned at once goes off in turn. 0 starts it this tick. |
| `layers` | `number` | `1` | — | — | — | Three.js layer mask (og.Vfx.layers). |

```rust
/// Where and how og.vfx.spawn plays an effect.
#[og::desc]
pub struct VfxSpawnDesc {
    /// The effect (og.load.vfx).
    pub asset: VfxAsset,
    /// Where: in the world, or in the parent's space with a parent.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its turn, as position.
    pub quaternion: Quaternion,
    /// An entity to follow (a sword's tip, a character's chest): the effect's entity becomes its child, so it moves with it and despawns with it.
    pub parent: Option<Entity>,
    /// Its size (og.Vfx.scale).
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Its tint (og.Vfx.tint).
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// The share of its particles born (og.Vfx.emission).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub emission: f32,
    /// Its hue turn (og.Vfx.hue).
    #[og::unit(rad)]
    pub hue: f32,
    /// Its params' values (og.Vfx.params; at most 4).
    pub params: List<f32>,
    /// Its seed (og.Vfx.seed); 0 takes one from the new entity's id, so each instance differs and a replay repeats it.
    pub seed: u32,
    /// Seconds before it starts (og.Vfx.startTick that many ticks on, rounded up): a chain of blasts spawned at once goes off in turn. 0 starts it this tick.
    #[og::min(0)]
    #[og::unit(s)]
    pub delay: f32,
    /// Three.js layer mask (og.Vfx.layers).
    #[og::default(1)]
    pub layers: u32,
}
```

<sub>Module `vfx` line 72</sub>
