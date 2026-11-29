<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-WheelPose"></a>

### `WheelPose` (struct)

A wheel of an og.Vehicle as the last step left it, for drawing.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The wheel's centre in world space. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | Its rotation (steering and spin) in world space. |
| `contact` | `boolean` | `false` | — | — | — | Whether it touches the ground. |
| `slip` | `number` | `0` | 0 … 1 | — | — | Regularised combined slip in either profile: zero gripping, towards one sliding; zero airborne. |
| `sideSpeed` | `number` | `0` | — | `mps` | — | How fast the tyre's contact moves sideways over the ground (along its axle; 0 in the air and in 2D): a slide's speed, for the squeal's pitch or a skid mark's darkness. |
| `entity` | `Entity` | `0` | — | — | — | The wheel's og.VehicleWheel entity; 0 for a vehicle's implicit wheels. |
| `suspensionCompression` | `number` | `0` | — | `m` | — | Rest length minus current suspension length in metres; negative at droop. |
| `load` | `number` | `0` | — | — | — | Normal load in newtons; zero airborne. |
| `contactPoint` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Contact point in world space; zero airborne. |
| `contactNormal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Ground normal in world space; zero airborne. |
| `groundEntity` | `Entity` | `0` | — | — | — | Ground collider entity; zero airborne. |
| `angularVelocity` | `number` | `0` | — | — | — | Wheel angular speed in rad/s, positive forwards in either profile. |

```rust
/// A wheel of an og.Vehicle as the last step left it, for drawing.
pub struct WheelPose {
    /// The wheel's centre in world space.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its rotation (steering and spin) in world space.
    pub quaternion: Quaternion,
    /// Whether it touches the ground.
    pub contact: bool,
    /// Regularised combined slip in either profile: zero gripping, towards one sliding; zero airborne.
    #[og::min(0)]
    #[og::max(1)]
    pub slip: f32,
    /// How fast the tyre's contact moves sideways over the ground (along its axle; 0 in the air and in 2D): a slide's speed, for the squeal's pitch or a skid mark's darkness.
    #[og::unit(mps)]
    pub sideSpeed: f32,
    /// The wheel's og.VehicleWheel entity; 0 for a vehicle's implicit wheels.
    pub entity: Entity,
    /// Rest length minus current suspension length in metres; negative at droop.
    #[og::unit(m)]
    pub suspensionCompression: f32,
    /// Normal load in newtons; zero airborne.
    pub load: f32,
    /// Contact point in world space; zero airborne.
    pub contactPoint: Vector3,
    /// Ground normal in world space; zero airborne.
    pub contactNormal: Vector3,
    /// Ground collider entity; zero airborne.
    pub groundEntity: Entity,
    /// Wheel angular speed in rad/s, positive forwards in either profile.
    pub angularVelocity: f32,
}
```

<sub>Module `physics` line 2798</sub>
