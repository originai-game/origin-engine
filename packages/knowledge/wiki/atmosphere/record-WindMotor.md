<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-WindMotor"></a>

### `og.WindMotor` (component)

A local push on the air at the entity's position, away from it (omni), along it (directional) or around it (vortex), fading to nothing at `radius`. Needs no og.Wind. In the tick it blows every og.Rope, og.Cloth and og.Garment hanging in its reach and carries a body with RigidBody.airDrag, the same on every run. Vegetation leans in it where the renderer simulates the wind (RenderCapabilities.compute; the 16 nearest the camera act), and the field carries the push on after the motor stops.

Token `og.WindMotor`, registered under the schema name `og.WindMotor`; its value type is `WindMotor`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `WindMotorKind` | `"omni"` | — | — | — | How it pushes. |
| `radius` | `number` | `6` | 0 … 200 | `m` | tunable | How far it reaches. |
| `strength` | `number` | `10` | 0 … 100 | `mps` | tunable | Its push at its centre, as a wind speed: vegetation leans by 0.05 of its height per m/s of it, as in og.Wind. |

```rust
/// A local push on the air at the entity's position, away from it (omni), along it (directional) or around it (vortex), fading to nothing at `radius`. Needs no og.Wind. In the tick it blows every og.Rope, og.Cloth and og.Garment hanging in its reach and carries a body with RigidBody.airDrag, the same on every run. Vegetation leans in it where the renderer simulates the wind (RenderCapabilities.compute; the 16 nearest the camera act), and the field carries the push on after the motor stops.
#[og::component]
#[og::split(render3d)]
pub struct WindMotor {
    /// How it pushes.
    pub kind: WindMotorKind,
    /// How far it reaches.
    #[og::default(6)]
    #[og::min(0)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// Its push at its centre, as a wind speed: vegetation leans by 0.05 of its height per m/s of it, as in og.Wind.
    #[og::default(10)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(mps)]
    #[og::tunable]
    pub strength: f32,
}
```

<sub>Module `atmosphere` line 787</sub>
