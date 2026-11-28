<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-IkSpace"></a>

### `IkSpace` (enum)

What an IK chain's target and pole are relative to.

A string: one of the variants below. The zero value is `"world"`.

| Variant | Doc |
|---|---|
| `"world"` | Positions in the frame the skeleton entity's og.Transform is written in (its position, rotation and scale are undone): true world for a skeleton entity without a parent, its parent's frame for a child. |
| `"model"` | The skeleton's model space. |

```rust
/// What an IK chain's target and pole are relative to.
pub enum IkSpace {
    /// Positions in the frame the skeleton entity's og.Transform is written in (its position, rotation and scale are undone): true world for a skeleton entity without a parent, its parent's frame for a child.
    world,
    /// The skeleton's model space.
    model,
}
```

<sub>Module `anim` line 95</sub>
