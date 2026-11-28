<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-RootMotionMode"></a>

### `RootMotionMode` (enum)

Where extracted root motion is applied.

A string: one of the variants below. The zero value is `"transform"`.

| Variant | Doc |
|---|---|
| `"transform"` | Write the entity Transform directly. |
| `"controller"` | Pass world displacement to CharacterController for collision-safe sweeping. |

```rust
/// Where extracted root motion is applied.
pub enum RootMotionMode {
    /// Write the entity Transform directly.
    transform,
    /// Pass world displacement to CharacterController for collision-safe sweeping.
    controller,
}
```

<sub>Module `anim` line 59</sub>
