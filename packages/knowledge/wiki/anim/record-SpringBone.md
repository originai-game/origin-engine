<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="record-SpringBone"></a>

### `og.SpringBone` (component)

A spring chain: joint and its parents swing towards animated tails under independent stiffness, drag, gravity and optional wind. tailOffset defines a leaf tail. Full Parent transforms, segment collision and JointLimit constrain the result. Applied after IK and look-at, top first. Tails and velocities are saved; a changed chain or detected teleport resets them.

Token `og.SpringBone`, registered under the schema name `og.SpringBone`; its value type is `SpringBone`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `skeleton` | `Entity` | `0` | — | — | — | The entity with the og.Skeleton whose joints this swings. |
| `joint` | `number` | `0` | ≥ 0 | — | — | The chain's last joint (an index into the skin's joints): the tip of a tail, an ear. |
| `bones` | `number` | `1` | 1 … 16 | — | — | How many joints swing: `joint` and its parents (1 is the joint alone). |
| `stiffness` | `number` | `0` | ≥ 0 | — | tunable | Restoring acceleration per metre of displacement; zero disables restoring force. |
| `drag` | `number` | `0` | ≥ 0 | — | tunable | Linear velocity decay per second, independent of stiffness; zero disables drag. |
| `tailOffset` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Explicit last joint tail in its local frame; zero uses its child. |
| `teleportDistance` | `number` | `0` | ≥ 0 | `m` | — | Root displacement that resets the chain; zero disables teleport detection. |
| `maxSpeed` | `number` | `0` | ≥ 0 | `mps` | tunable | Maximum tail velocity; zero disables the cap. |
| `wind` | `number` | `0` | ≥ 0 | — | tunable | Coupling to world wind velocity; zero disables wind. |
| `gravity` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps2` | — | An acceleration on every tail, in `space` (three-vrm's gravityDir times gravityPower): (0, -9.8, 0) makes a chain droop. |
| `space` | `SpringSpace` | `"world"` | — | — | — | World (including all Parent transforms, so the chain lags behind entity and parent motion) or model (only animation moves it). |
| `weight` | `number` | `1` | 0 … 1 | — | tunable | How much of the swing is applied (0 = the animated pose, 1 = the spring's). |
| `radius` | `number` | `0` | ≥ 0 | `m` | tunable | Bone segment radius in joint-local metres, scaled with the joint and skeleton for spring and world collisions (0: a line). |
| `colliders` | `number` | `4294967295` | — | — | — | The og.SpringCollider layers the tails are pushed out of, as bits: a collider on the same skeleton counts when its `layers` meet these. |
| `worldColliders` | `number` | `0` | — | — | — | World collider layers tested against each bone segment; zero disables world collision. |
| `lag` | `number` | `0` | — | `m` | read only | Written: the farthest a tail is from its animated place this tick. |

```rust
/// A spring chain: joint and its parents swing towards animated tails under independent stiffness, drag, gravity and optional wind. tailOffset defines a leaf tail. Full Parent transforms, segment collision and JointLimit constrain the result. Applied after IK and look-at, top first. Tails and velocities are saved; a changed chain or detected teleport resets them.
#[og::component]
pub struct SpringBone {
    /// The entity with the og.Skeleton whose joints this swings.
    pub skeleton: Entity,
    /// The chain's last joint (an index into the skin's joints): the tip of a tail, an ear.
    #[og::min(0)]
    pub joint: u32,
    /// How many joints swing: `joint` and its parents (1 is the joint alone).
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(16)]
    pub bones: u32,
    /// Restoring acceleration per metre of displacement; zero disables restoring force.
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// Linear velocity decay per second, independent of stiffness; zero disables drag.
    #[og::min(0)]
    #[og::tunable]
    pub drag: f32,
    /// Explicit last joint tail in its local frame; zero uses its child.
    #[og::unit(m)]
    pub tailOffset: Vector3,
    /// Root displacement that resets the chain; zero disables teleport detection.
    #[og::min(0)]
    #[og::unit(m)]
    pub teleportDistance: f32,
    /// Maximum tail velocity; zero disables the cap.
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub maxSpeed: f32,
    /// Coupling to world wind velocity; zero disables wind.
    #[og::min(0)]
    #[og::tunable]
    pub wind: f32,
    /// An acceleration on every tail, in `space` (three-vrm's gravityDir times gravityPower): (0, -9.8, 0) makes a chain droop.
    #[og::unit(mps2)]
    pub gravity: Vector3,
    /// World (including all Parent transforms, so the chain lags behind entity and parent motion) or model (only animation moves it).
    pub space: SpringSpace,
    /// How much of the swing is applied (0 = the animated pose, 1 = the spring's).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// Bone segment radius in joint-local metres, scaled with the joint and skeleton for spring and world collisions (0: a line).
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// The og.SpringCollider layers the tails are pushed out of, as bits: a collider on the same skeleton counts when its `layers` meet these.
    #[og::default(4294967295)]
    pub colliders: u32,
    /// World collider layers tested against each bone segment; zero disables world collision.
    pub worldColliders: u32,
    /// Written: the farthest a tail is from its animated place this tick.
    #[og::unit(m)]
    #[og::readonly]
    pub lag: f32,
}
```

<sub>Module `anim` line 578</sub>
