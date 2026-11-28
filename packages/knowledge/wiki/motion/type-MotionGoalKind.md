<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-MotionGoalKind"></a>

### `MotionGoalKind` (enum)

What a goal asks for.

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | No goal: the character holds where its last goal left it. |
| `"pose"` | A library pose where the character stands, keeping its facing. |
| `"place"` | A library pose at a place, facing a heading. |
| `"face"` | Turn to a heading where the character stands. |
| `"walkTo"` | Walk or run to a point, then take a pose. |
| `"jump"` | Jump: prepare, take off, fly the simulation's ballistic arc, land and recover. |

```rust
/// What a goal asks for.
pub enum MotionGoalKind {
    /// No goal: the character holds where its last goal left it.
    none,
    /// A library pose where the character stands, keeping its facing.
    pose,
    /// A library pose at a place, facing a heading.
    place,
    /// Turn to a heading where the character stands.
    face,
    /// Walk or run to a point, then take a pose.
    walkTo,
    /// Jump: prepare, take off, fly the simulation's ballistic arc, land and recover.
    jump,
}
```

<sub>Module `motion` line 19</sub>
