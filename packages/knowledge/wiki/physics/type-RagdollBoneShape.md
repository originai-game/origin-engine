<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-RagdollBoneShape"></a>

### `RagdollBoneShape` (enum)

The collider fitted along a ragdoll bone.

A string: one of the variants below. The zero value is `"capsule"`.

| Variant | Doc |
|---|---|
| `"capsule"` | Capsule along the bone axis. |
| `"box"` | Box along the bone axis. |
| `"sphere"` | Sphere at the bone's midpoint. |

```rust
/// The collider fitted along a ragdoll bone.
pub enum RagdollBoneShape {
    /// Capsule along the bone axis.
    capsule,
    /// Box along the bone axis.
    r#box,
    /// Sphere at the bone's midpoint.
    sphere,
}
```

<sub>Module `physics` line 2818</sub>
