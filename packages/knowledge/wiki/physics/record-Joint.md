<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Joint"></a>

### `og.Joint` (component)

A joint between two bodies (or a body and a point of the world). The component may sit on one of the bodies (`body` 0) or on an entity of its own, so one body can have several joints. Anchors are in each body's frame (rotated and moved with it, not scaled); without `other` the second anchor is a world point. A joint whose bodies are not both `og.RigidBody` entities does nothing until they are.

Token `og.Joint`, registered under the schema name `og.Joint`; its value type is `Joint`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `JointType` | `"fixed"` | — | — | label “Kind” | fixed, revolute (a hinge), prismatic (a slider), spring, rope, ball or generic (6-DOF). |
| `body` | `Entity` | `0` | — | — | — | The first body; 0 is this entity. |
| `other` | `Entity` | `0` | — | — | — | The second body; 0 joins the first one to the world at `otherAnchor`. |
| `anchor` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `none` | Where the joint sits on the first body, in its frame. |
| `otherAnchor` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `hook` | Where it sits on the second body, in its frame (a world point without `other`). |
| `axis` | `Vector3` | `{ x: 1, y: 0, z: 0 }` | — | — | — | The hinge or slide axis in the first body's frame (a hinge in 2D turns about z). |
| `limits` | `boolean` | `false` | — | — | — | Whether `min`..`max` bound the hinge angle (rad), the slide (m) or a ball joint's swing/twist. |
| `min` | `number` | `0` | — | — | — | The lower limit: radians for a hinge, metres for a slider. |
| `max` | `number` | `0` | — | — | — | The upper limit. |
| `motor` | `JointMotor` | `"none"` | — | — | — | none, velocity (drive at motorTarget speed) or position (spring to motorTarget). |
| `motorTarget` | `number` | `0` | — | — | tunable | The motor's target speed (rad/s, m/s) or angle or position (rad, m). |
| `motorStiffness` | `number` | `50` | ≥ 0 | — | tunable | A position motor's stiffness; a velocity motor's strength. |
| `motorDamping` | `number` | `5` | ≥ 0 | — | tunable | A position motor's damping. |
| `motorMaxForce` | `number` | `0` | ≥ 0 | — | tunable | The most force (or torque) the motor applies; 0 is unbounded. |
| `restLength` | `number` | `1` | ≥ 0 | `m` | tunable | A spring's rest length. |
| `stiffness` | `number` | `40` | ≥ 0 | — | tunable | A spring's stiffness (N/m). |
| `damping` | `number` | `2` | ≥ 0 | — | tunable | A spring's damping (N·s/m). |
| `length` | `number` | `2` | ≥ 0 | `m` | tunable | A rope's longest distance between the anchors. |
| `collide` | `boolean` | `false` | — | — | — | Whether the two bodies still collide with each other. |
| `value` | `number` | `0` | — | — | read only | Written: the hinge angle (rad) or the slide (m) after the step; the anchors' distance for springs and ropes. |
| `breakForce` | `number` | `0` | ≥ 0 | `newton` | tunable | The force the joint holds before it breaks (JointBroken, `broken`): the solver's load on it through the step. 0 never breaks. |
| `breakTorque` | `number` | `0` | ≥ 0 | `newtonMetre` | tunable | The torque about its anchor it holds before it breaks, as breakForce (a shelf bracket, a cantilevered beam); 0 never breaks. |
| `broken` | `boolean` | `false` | — | — | — | Written: true once the joint broke; a broken joint holds nothing. Write false to mend it, rebuilt where its bodies are now. |
| `lockAxes` | `number` | `0` | 0 … 63 | — | — | Locked axes for a `generic` joint, using the same LOCK_* bits as RigidBody.lock. |
| `motorModel` | `JointMotorModel` | `"acceleration"` | — | — | — | How motor stiffness and damping are interpreted: acceleration (mass-independent) or force. |

```rust
/// A joint between two bodies (or a body and a point of the world). The component may sit on one of the bodies (`body` 0) or on an entity of its own, so one body can have several joints. Anchors are in each body's frame (rotated and moved with it, not scaled); without `other` the second anchor is a world point. A joint whose bodies are not both `og.RigidBody` entities does nothing until they are.
#[og::component]
pub struct Joint {
    /// fixed, revolute (a hinge), prismatic (a slider), spring, rope, ball or generic (6-DOF).
    #[og::label("Kind")]
    pub kind: JointType,
    /// The first body; 0 is this entity.
    pub body: Entity,
    /// The second body; 0 joins the first one to the world at `otherAnchor`.
    pub other: Entity,
    /// Where the joint sits on the first body, in its frame.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub anchor: Vector3,
    /// Where it sits on the second body, in its frame (a world point without `other`).
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub otherAnchor: Vector3,
    /// The hinge or slide axis in the first body's frame (a hinge in 2D turns about z).
    #[og::default(1, 0, 0)]
    pub axis: Vector3,
    /// Whether `min`..`max` bound the hinge angle (rad), the slide (m) or a ball joint's swing/twist.
    pub limits: bool,
    /// The lower limit: radians for a hinge, metres for a slider.
    pub min: f32,
    /// The upper limit.
    pub max: f32,
    /// none, velocity (drive at motorTarget speed) or position (spring to motorTarget).
    pub motor: JointMotor,
    /// The motor's target speed (rad/s, m/s) or angle or position (rad, m).
    #[og::tunable]
    pub motorTarget: f32,
    /// A position motor's stiffness; a velocity motor's strength.
    #[og::default(50)]
    #[og::min(0)]
    #[og::tunable]
    pub motorStiffness: f32,
    /// A position motor's damping.
    #[og::default(5)]
    #[og::min(0)]
    #[og::tunable]
    pub motorDamping: f32,
    /// The most force (or torque) the motor applies; 0 is unbounded.
    #[og::min(0)]
    #[og::tunable]
    pub motorMaxForce: f32,
    /// A spring's rest length.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub restLength: f32,
    /// A spring's stiffness (N/m).
    #[og::default(40)]
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// A spring's damping (N·s/m).
    #[og::default(2)]
    #[og::min(0)]
    #[og::tunable]
    pub damping: f32,
    /// A rope's longest distance between the anchors.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub length: f32,
    /// Whether the two bodies still collide with each other.
    pub collide: bool,
    /// Written: the hinge angle (rad) or the slide (m) after the step; the anchors' distance for springs and ropes.
    #[og::readonly]
    pub value: f32,
    /// The force the joint holds before it breaks (JointBroken, `broken`): the solver's load on it through the step. 0 never breaks.
    #[og::min(0)]
    #[og::unit(newton)]
    #[og::tunable]
    pub breakForce: f32,
    /// The torque about its anchor it holds before it breaks, as breakForce (a shelf bracket, a cantilevered beam); 0 never breaks.
    #[og::min(0)]
    #[og::unit(newtonMetre)]
    #[og::tunable]
    pub breakTorque: f32,
    /// Written: true once the joint broke; a broken joint holds nothing. Write false to mend it, rebuilt where its bodies are now.
    pub broken: bool,
    /// Locked axes for a `generic` joint, using the same LOCK_* bits as RigidBody.lock.
    #[og::min(0)]
    #[og::max(63)]
    pub lockAxes: u32,
    /// How motor stiffness and damping are interpreted: acceleration (mass-independent) or force.
    pub motorModel: JointMotorModel,
}
```

<sub>Module `physics` line 518</sub>
