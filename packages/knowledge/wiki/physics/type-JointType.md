<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-JointType"></a>

### `JointType` (enum)

How a joint holds its two bodies: Joint.kind.

A string: one of the variants below. The zero value is `"fixed"`.

| Variant | Doc |
|---|---|
| `"fixed"` | The two bodies move as one. |
| `"revolute"` | A hinge about `axis` (2D: about z), with optional limits and a motor. |
| `"prismatic"` | A slider along `axis`, with optional limits and a motor. |
| `"spring"` | A damped spring pulling the anchors to `restLength` apart. |
| `"rope"` | A rope: the anchors stay at most `length` apart, free inside it. |
| `"ball"` | A ball and socket (3D; the 2D profile treats it as a hinge). |
| `"generic"` | A 6-DOF generic joint whose locked axes are `lockAxes`. |

```rust
/// How a joint holds its two bodies: Joint.kind.
pub enum JointType {
    /// The two bodies move as one.
    fixed,
    /// A hinge about `axis` (2D: about z), with optional limits and a motor.
    revolute,
    /// A slider along `axis`, with optional limits and a motor.
    prismatic,
    /// A damped spring pulling the anchors to `restLength` apart.
    spring,
    /// A rope: the anchors stay at most `length` apart, free inside it.
    rope,
    /// A ball and socket (3D; the 2D profile treats it as a hinge).
    ball,
    /// A 6-DOF generic joint whose locked axes are `lockAxes`.
    generic,
}
```

<sub>Module `physics` line 470</sub>
