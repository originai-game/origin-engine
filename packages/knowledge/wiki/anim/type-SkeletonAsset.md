<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-SkeletonAsset"></a>

### `SkeletonAsset` (handle)

A rig: a glTF's nodes in topological order with their rest transforms, and its skins (joints and inverse bind matrices).

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A rig: a glTF's nodes in topological order with their rest transforms, and its skins (joints and inverse bind matrices).
#[og::handle]
pub struct SkeletonAsset;
```

<sub>Module `anim` line 21</sub>
