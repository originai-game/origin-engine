<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-RigidBodyType"></a>

### `RigidBodyType` (enum)

A body's simulation mode. Fixed has Rapier's meaning; kinematic is the engine's combined Velocity/Transform contract.

A string: one of the variants below. The zero value is `"dynamic"`.

| Variant | Doc |
|---|---|
| `"dynamic"` | Moved by the solver; Transform and Velocity are written back every tick. |
| `"fixed"` | Not moved by the solver; collides with dynamic bodies. |
| `"kinematic"` | Velocity moves it each tick; a Transform write teleports it first. Without Velocity it stays at Transform. It pushes dynamic bodies and carries controllers. Transform is not a next-position target from which velocity is inferred. |

```rust
/// A body's simulation mode. Fixed has Rapier's meaning; kinematic is the engine's combined Velocity/Transform contract.
pub enum RigidBodyType {
    /// Moved by the solver; Transform and Velocity are written back every tick.
    dynamic,
    /// Not moved by the solver; collides with dynamic bodies.
    fixed,
    /// Velocity moves it each tick; a Transform write teleports it first. Without Velocity it stays at Transform. It pushes dynamic bodies and carries controllers. Transform is not a next-position target from which velocity is inferred.
    kinematic,
}
```

<sub>Module `physics` line 44</sub>
