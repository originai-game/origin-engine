<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-JointMotor"></a>

### `JointMotor` (enum)

What drives a joint: Joint.motor.

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | No motor. |
| `"velocity"` | Drive towards `motorTarget` speed (rad/s or m/s). |
| `"position"` | Spring towards `motorTarget` angle or position (a servo). |

```rust
/// What drives a joint: Joint.motor.
pub enum JointMotor {
    /// No motor.
    none,
    /// Drive towards `motorTarget` speed (rad/s or m/s).
    velocity,
    /// Spring towards `motorTarget` angle or position (a servo).
    position,
}
```

<sub>Module `physics` line 487</sub>
