<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-SpringColliderShape"></a>

### `SpringColliderShape` (enum)

The shape of a spring collider.

A string: one of the variants below. The zero value is `"sphere"`.

| Variant | Doc |
|---|---|
| `"sphere"` | A ball of `radius` about `offset`. |
| `"capsule"` | A capsule of `radius` about the segment from `offset` to `tail`. |
| `"plane"` | A plane through offset with tail as its local normal. |

```rust
/// The shape of a spring collider.
pub enum SpringColliderShape {
    /// A ball of `radius` about `offset`.
    sphere,
    /// A capsule of `radius` about the segment from `offset` to `tail`.
    capsule,
    /// A plane through offset with tail as its local normal.
    plane,
}
```

<sub>Module `anim` line 642</sub>
