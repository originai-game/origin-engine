<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-RagdollJointKind"></a>

### `RagdollJointKind` (enum)

A ragdoll joint's angular degrees of freedom.

A string: one of the variants below. The zero value is `"coneTwist"`.

| Variant | Doc |
|---|---|
| `"coneTwist"` | Swing cone and twist about the bone axis. |
| `"hinge"` | One angular degree of freedom about hingeAxis. |

```rust
/// A ragdoll joint's angular degrees of freedom.
pub enum RagdollJointKind {
    /// Swing cone and twist about the bone axis.
    coneTwist,
    /// One angular degree of freedom about hingeAxis.
    hinge,
}
```

<sub>Module `physics` line 2833</sub>
