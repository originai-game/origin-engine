<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="type-WindMotorKind"></a>

### `WindMotorKind` (enum)

How an og.WindMotor pushes the wind.

A string: one of the variants below. The zero value is `"omni"`.

| Variant | Doc |
|---|---|
| `"omni"` | Outward from its centre: a blast, a landing, a horse's hooves. |
| `"directional"` | Along the entity's -Z, as a light shines (vegetation takes the horizontal part): a fan, an updraft, a rotor's downwash leaning the grass one way. |
| `"vortex"` | Around its centre, counter-clockwise seen from above (in 2D, about z): a whirlwind, a spell. |

```rust
/// How an og.WindMotor pushes the wind.
pub enum WindMotorKind {
    /// Outward from its centre: a blast, a landing, a horse's hooves.
    omni,
    /// Along the entity's -Z, as a light shines (vegetation takes the horizontal part): a fan, an updraft, a rotor's downwash leaning the grass one way.
    directional,
    /// Around its centre, counter-clockwise seen from above (in 2D, about z): a whirlwind, a spell.
    vortex,
}
```

<sub>Module `atmosphere` line 773</sub>
