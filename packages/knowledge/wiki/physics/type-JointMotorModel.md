<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-JointMotorModel"></a>

### `JointMotorModel` (enum)

How a joint motor interprets stiffness and damping: Joint.motorModel.

A string: one of the variants below. The zero value is `"acceleration"`.

| Variant | Doc |
|---|---|
| `"acceleration"` | Stiffness and damping act as acceleration (mass-independent). |
| `"force"` | Stiffness and damping act as force or torque (N/m or N·m/rad). |

```rust
/// How a joint motor interprets stiffness and damping: Joint.motorModel.
pub enum JointMotorModel {
    /// Stiffness and damping act as acceleration (mass-independent).
    acceleration,
    /// Stiffness and damping act as force or torque (N/m or N·m/rad).
    force,
}
```

<sub>Module `physics` line 501</sub>
