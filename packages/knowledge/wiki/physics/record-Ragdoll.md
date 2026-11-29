<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Ragdoll"></a>

### `og.Ragdoll` (component)

An explicit rest-pose rig of shaped bones and limited joints. Selected boneMask indices become dynamic with weight, inheriting animation COM velocities; other bones follow animation. Local rotations blend with FK over blendTime. Optional PD motors track animation and driveTransform follows the root. Owner and adjacent contacts are excluded pairwise; other ragdolls can collide. Bodies and motors are saved state, not entities.

Also known as: physical animation, death fall, limp body, Unreal physics asset, Unity ragdoll wizard

Token `og.Ragdoll`, registered under the schema name `og.Ragdoll`; its value type is `Ragdoll`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `boneMask` | `readonly number[]` | `[]` | — | — | a list of at most 64 `u32` (`List.u32.64`): reads a frozen copy, writes a whole array | Rig indices of dynamic bones; an empty list enables none. |
| `motorStiffness` | `number` | `0` | ≥ 0 | — | tunable | PD joint restoring stiffness; zero disables position drive. |
| `motorDamping` | `number` | `0` | ≥ 0 | — | tunable | PD joint velocity damping; zero disables it. |
| `driveTransform` | `boolean` | `false` | — | — | — | Move the entity with the simulated root bone. |
| `layers` | `number` | `0` | — | — | — | Collision membership bits; zero disables contacts. |
| `mask` | `number` | `0` | — | — | — | Collision filter bits; zero disables contacts. |
| `weight` | `number` | `0` | 0 … 1 | — | tunable | 0 animated, 1 ragdoll. Set it to 1 on a hit; back to 0 to recover. |
| `blendTime` | `number` | `0.25` | ≥ 0 | `s` | tunable | How long the blend between animation and physics takes, both ways. |
| `mass` | `number` | `60` | ≥ 0.1 | `kg` | tunable | Mass shared by length among bones without a per-bone mass override. |
| `thickness` | `number` | `0.22` | 0.01 … 1 | — | tunable | A bone capsule's radius as a fraction of its length. |
| `jointLimit` | `number` | `0.9` | 0 … 3.1 | `rad` | tunable | How far each joint bends from the rest pose. |
| `damping` | `number` | `0.6` | 0 … 20 | `perSecond` | tunable | How much of their motion the bones lose per second. |
| `impulse` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Total activation impulse distributed among newly dynamic bones in proportion to mass. |
| `blend` | `number` | `0` | — | — | read only | Written: the blend in use (0 animation .. 1 physics). |

```rust
/// An explicit rest-pose rig of shaped bones and limited joints. Selected boneMask indices become dynamic with weight, inheriting animation COM velocities; other bones follow animation. Local rotations blend with FK over blendTime. Optional PD motors track animation and driveTransform follows the root. Owner and adjacent contacts are excluded pairwise; other ragdolls can collide. Bodies and motors are saved state, not entities.
#[og::aliases(
    "physical animation, death fall, limp body, Unreal physics asset, Unity ragdoll wizard"
)]
#[og::component]
pub struct Ragdoll {
    /// Rig indices of dynamic bones; an empty list enables none.
    pub boneMask: List<u32, 64>,
    /// PD joint restoring stiffness; zero disables position drive.
    #[og::min(0)]
    #[og::tunable]
    pub motorStiffness: f32,
    /// PD joint velocity damping; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub motorDamping: f32,
    /// Move the entity with the simulated root bone.
    pub driveTransform: bool,
    /// Collision membership bits; zero disables contacts.
    pub layers: u32,
    /// Collision filter bits; zero disables contacts.
    pub mask: u32,
    /// 0 animated, 1 ragdoll. Set it to 1 on a hit; back to 0 to recover.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// How long the blend between animation and physics takes, both ways.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub blendTime: f32,
    /// Mass shared by length among bones without a per-bone mass override.
    #[og::default(60)]
    #[og::min(0.1)]
    #[og::unit(kg)]
    #[og::tunable]
    pub mass: f32,
    /// A bone capsule's radius as a fraction of its length.
    #[og::default(0.22)]
    #[og::min(0.01)]
    #[og::max(1)]
    #[og::tunable]
    pub thickness: f32,
    /// How far each joint bends from the rest pose.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(3.1)]
    #[og::unit(rad)]
    #[og::tunable]
    pub jointLimit: f32,
    /// How much of their motion the bones lose per second.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// Total activation impulse distributed among newly dynamic bones in proportion to mass.
    pub impulse: Vector3,
    /// Written: the blend in use (0 animation .. 1 physics).
    #[og::readonly]
    pub blend: f32,
}
```

<sub>Module `physics` line 2089</sub>
