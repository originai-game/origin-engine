<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-JointBroken"></a>

### `og.JointBroken` (event)

A joint broke during the tick: the solver's force or torque on it passed its breakForce or breakTorque. Sent in joint entity order; the joint's `broken` is set, and its bodies part.

Token `og.JointBroken`, registered under the schema name `og.JointBroken`; its value type is `JointBroken`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `joint` | `Entity` | `0` | — | — | — | The og.Joint's entity. |
| `body` | `Entity` | `0` | — | — | — | Its first body. |
| `other` | `Entity` | `0` | — | — | — | Its second body; 0 for the world. |
| `force` | `number` | `0` | — | `newton` | — | The force it carried when it broke. |
| `torque` | `number` | `0` | — | `newtonMetre` | — | The torque about its anchor it carried when it broke. |

```rust
/// A joint broke during the tick: the solver's force or torque on it passed its breakForce or breakTorque. Sent in joint entity order; the joint's `broken` is set, and its bodies part.
#[og::event]
pub struct JointBroken {
    /// The og.Joint's entity.
    pub joint: Entity,
    /// Its first body.
    pub body: Entity,
    /// Its second body; 0 for the world.
    pub other: Entity,
    /// The force it carried when it broke.
    #[og::unit(newton)]
    pub force: f32,
    /// The torque about its anchor it carried when it broke.
    #[og::unit(newtonMetre)]
    pub torque: f32,
}
```

<sub>Module `physics` line 398</sub>
